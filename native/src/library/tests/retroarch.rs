use super::*;
use crate::store::Change;

#[test]
fn automatic_matches_rank_compatible_cores_per_console_including_disc_sets() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let exe = file(root, "retroarch.exe", []);
    file(root, "retroarch.cfg", []);
    for stem in [
        "gpsp",
        "mgba",
        "gambatte",
        "bsnes",
        "snes9x",
        "mednafen_psx",
        "pcsx_rearmed",
    ] {
        file(root, &format!("cores/{stem}_libretro.dll"), []);
    }
    file(root, "roms/A.gba", []);
    file(root, "roms/B.sfc", []);
    file(root, "roms/First.chd", []);
    file(root, "roms/Second.chd", []);
    file(root, "roms/C.m3u", "First.chd\nSecond.chd");
    file(root, "roms/D.gb", []);
    let lib = collect(root, None, vec![exe], vec![]);
    assert_eq!(lib.games.len(), 4);
    for (i, expected) in ["mgba", "snes9x", "pcsx_rearmed", "gambatte"]
        .iter()
        .enumerate()
    {
        assert_eq!(lib.plan(i).unwrap().core.unwrap().name, *expected);
    }
}

#[test]
fn playlist_default_applies_to_one_console_and_saved_game_still_wins() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let exe = file(root, "retroarch.exe", []);
    file(
        root,
        "retroarch.cfg",
        r#"playlist_directory = ":/My lists""#,
    );
    let mgba = file(root, "cores/mgba_libretro.dll", []);
    let gpsp = file(root, "cores/gpsp_libretro.dll", []);
    file(root, "cores/gambatte_libretro.dll", []);
    let game = file(root, "roms/A.gba", []);
    file(root, "roms/B.gba", []);
    file(root, "roms/C.gb", []);
    let list = file(
        root,
        "My lists/Nintendo - Game Boy Advance.lpl",
        json!({
            "default_core_path": r"C:\Old install\GPSP_libretro.DLL",
            "items": [{"core_path": "mgba_libretro.dll"}]
        })
        .to_string(),
    );
    let mut db = Store::open(&root.join("library.sqlite3")).unwrap();
    db.save_launch(
        &game,
        "retroarch:gpsp",
        &options::LaunchSettings {
            arguments: "--verbose".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let scan = |db: &mut Store| collect(root, Some(db), vec![exe.clone()], vec![]);
    let lib = scan(&mut db);
    assert_eq!(lib.plan(0).unwrap().core.unwrap().path, gpsp);
    assert_eq!(lib.plan(0).unwrap().flags, ["--verbose"]);
    assert!(lib.plan(1).unwrap().flags.is_empty());
    assert_eq!(lib.plan(1).unwrap().core.unwrap().path, gpsp);
    assert_eq!(lib.plan(2).unwrap().core.unwrap().name, "gambatte");
    db.change(Change::Match(
        game.clone(),
        Some(GameMatch {
            emulator: "retroarch:mgba".into(),
            system: "gba".into(),
        }),
    ))
    .unwrap();
    let lib = scan(&mut db);
    assert_eq!(lib.plan(0).unwrap().core.unwrap().path, mgba);
    assert!(lib.plan(0).unwrap().flags.is_empty());
    assert_eq!(lib.plan(1).unwrap().core.unwrap().path, gpsp);
    db.save_launch(
        &game,
        "retroarch:mgba",
        &options::LaunchSettings {
            fullscreen: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    db.change(Change::Match(game, None)).unwrap();
    let lib = scan(&mut db);
    assert_eq!(lib.plan(0).unwrap().core.unwrap().path, gpsp);
    assert_eq!(lib.plan(0).unwrap().flags, ["--verbose"]);
    for invalid in [
        r#"{"default_core_path":"unknown_libretro.dll"}"#,
        r#"{"default_core_path":"gambatte_libretro.dll"}"#,
        r#"{"default_core_path":"DETECT"}"#,
        "{broken",
    ] {
        fs::write(&list, invalid).unwrap();
        let lib = scan(&mut db);
        assert_eq!(lib.plan(0).unwrap().flags, ["-f"]);
        assert_eq!(lib.plan(1).unwrap().core.unwrap().path, mgba);
        assert!(lib.issues.is_empty());
    }
}

#[test]
fn reads_configured_core_folders_and_intersects_metadata_with_console_formats() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let exe = file(root, "RetroArch.exe", []);
    let cfg = file(
        root,
        "retroarch.cfg",
        format!(
            "\u{feff}libretro_directory = \":\\Core #1\" # portable\nlibretro_info_path = \"{}\"",
            root.join("Core info").display()
        ),
    );
    let core = file(root, r"Core #1\custom_libretro.DLL", []);
    file(
        root,
        "Core info/custom_libretro.info",
        r#"
        corename = "Example"
        database = "Nintendo - Game Boy|Nintendo - Game Boy Advance"
        supported_extensions = "GBA|chd|exe|zip"
    "#,
    );
    file(root, "Core #1/helper.dll", []);
    file(root, "Core #1/unrelated_libretro.dll", []);
    file(root, "Core #1/other_libretro.dll.bak", []);
    file(root, "cores/snes9x_libretro.dll", []);
    file(root, "roms/Other.gb", []);
    file(root, "roms/Disc.chd", []);
    file(root, "roms/Other.sfc", []);
    let game = file(root, r"roms\Space & stars.gba", []);
    let lib = collect(root, None, vec![exe.clone()], vec![]);
    assert_eq!(lib.installs.len(), 1);
    assert_eq!(lib.installs[0].cores.len(), 1);
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].system, "gba");
    let plan = lib.plan(0).unwrap();
    assert_eq!(plan.core.as_ref().unwrap().name, "Example");
    let cmd = plan.command().unwrap();
    assert_eq!(cmd.get_program(), exe);
    assert_eq!(cmd.get_current_dir(), Some(root));
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [
            std::ffi::OsStr::new("-L"),
            core.as_os_str(),
            game.as_os_str()
        ]
    );
    fs::write(cfg, "libretro_directory = \"default\"").unwrap();
    assert!(plan.check().is_err());
}

#[test]
fn saved_cores_use_stable_ids_across_rescans_and_never_fall_back_silently() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let exe = file(root, "Portable/retroarch.exe", []);
    file(root, "Portable/retroarch.cfg", []);
    let core = file(root, "Portable/cores/mgba_libretro.dll", []);
    let game = file(root, "Collection/Game.gb", []);
    let db_path = root.join("library.sqlite3");
    let change = |change| Store::open(&db_path).unwrap().change(change).unwrap();
    change(Change::Emulator("retroarch".into(), Some(exe)));
    change(Change::AddFolder(MIXED.into(), root.join("Collection")));
    let scan = || {
        collect(
            root,
            Some(&mut Store::open(&db_path).unwrap()),
            vec![],
            vec![],
        )
    };
    let lib = scan();
    assert!(!lib.installs[0].automatic);
    let choice = lib.choices(&game).next().unwrap();
    let id = lib.installs[choice.install].match_id(choice.core);
    assert_eq!(id, "retroarch:mgba");
    change(Change::Match(
        game.clone(),
        Some(GameMatch {
            emulator: id.into(),
            system: "gb".into(),
        }),
    ));
    let gambatte = file(root, "Portable/cores/gambatte_libretro.dll", []);
    let lib = scan();
    assert!(lib.games[0].manual);
    let plan = lib.plan(0).unwrap();
    assert_eq!(plan.core.as_ref().unwrap().path, core);
    fs::remove_file(&core).unwrap();
    assert!(plan.check().is_err());
    let lib = scan();
    assert!(lib.games.is_empty());
    assert!(lib.pending[0].reason.contains("mgba"));
    fs::remove_file(&gambatte).unwrap();
    assert_eq!(scan().pending.len(), 1);
    fs::write(&gambatte, []).unwrap();
    change(Change::Match(game.clone(), None));
    assert_eq!(scan().plan(0).unwrap().core.unwrap().path, gambatte);
    let standalone = file(root, "standalone/mGBA.exe", []);
    change(Change::Emulator("mgba".into(), Some(standalone.clone())));
    let lib = scan();
    assert_eq!(lib.choices(&game).count(), 2);
    assert_eq!(lib.plan(0).unwrap().executable, standalone);
}

#[test]
fn missing_only_core_keeps_its_archived_game_in_review() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let exe = file(root, "retroarch.exe", []);
    file(root, "retroarch.cfg", []);
    let dll = file(root, "cores/mgba_libretro.dll", []);
    archives::pack(root, "roms/Pack.zip", &[("Subfolder/Game.gba", "rom")]);
    let mut db = Store::open(&root.join("library.sqlite3")).unwrap();
    let scan = |db: &mut Store| collect(root, Some(db), vec![exe.clone()], vec![]);
    let game = scan(&mut db).games.remove(0);
    db.change(Change::Match(
        game.path.clone(),
        Some(GameMatch {
            emulator: "retroarch:mgba".into(),
            system: "gba".into(),
        }),
    ))
    .unwrap();
    fs::remove_file(dll).unwrap();
    let lib = scan(&mut db);
    assert!(lib.installs[0].cores.is_empty());
    assert_eq!(lib.pending[0].path, game.path);
    assert!(lib.pending[0].manual && lib.pending[0].reason.contains("mgba"));
}

#[test]
fn playlist_requires_a_core_that_supports_its_discs_and_archive_uses_the_inner_rom() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "RetroArch-Win64/retroarch.exe", []);
    file(root, "RetroArch-Win64/retroarch.cfg", []);
    let base = root.join("RetroArch-Win64");
    file(&base, "cores/mgba_libretro.dll", []);
    file(&base, "cores/pcsx_rearmed_libretro.dll", []);
    file(&base, "cores/limited_libretro.dll", []);
    file(
        &base,
        "info/limited_libretro.info",
        "systemid = \"playstation\"\nsupported_extensions = \"cue|m3u\"",
    );
    file(&base, "roms/First.chd", []);
    file(&base, "roms/Second.chd", []);
    let list = file(&base, "roms/Adventure.m3u", "First.chd\nSecond.chd");
    archives::pack(&base, "roms/Pack.zip", &[("Puzzle.gba", "data")]);
    let lib = collect(root, None, vec![], config::portable_roots(root).collect());
    assert_eq!(lib.games.len(), 2);
    assert_eq!(lib.choices(&list).count(), 1);
    let plan = lib.plan(0).unwrap();
    assert_eq!(plan.game, list);
    assert_eq!(plan.core.as_ref().unwrap().id, "retroarch:pcsx_rearmed");
    plan.check().unwrap();
    let plan = lib.plan(1).unwrap();
    assert_eq!(plan.core.as_ref().unwrap().id, "retroarch:mgba");
    plan.check().unwrap();
    assert!(plan.command().is_err());
    file(
        &base,
        "info/pcsx_rearmed_libretro.info",
        "systemid = \"playstation\"\nsupported_extensions = \"chd\"",
    );
    let lib = collect(root, None, vec![], config::portable_roots(root).collect());
    let plan = lib.plan(0).unwrap();
    assert!(plan.game.ends_with("First.chd"));
    plan.check().unwrap();
}

#[test]
#[ignore = "runs trusted real mGBA and Gambatte cores from a disposable portable RetroArch install"]
fn portable_retroarch_smoke() {
    use std::{os::windows::process::CommandExt, thread};
    let exe = PathBuf::from(
        std::env::var_os("ADDEDAMI_TEST_RETROARCH")
            .expect("Set ADDEDAMI_TEST_RETROARCH to the temporary retroarch.exe"),
    );
    let dir = tempdir().unwrap();
    let root = dir.path();
    // Synthetic 32 KiB cartridge. Its only instruction loops at the entry point.
    let mut bytes = vec![0u8; 32768];
    bytes[256..258].copy_from_slice(&[0x18, 0xfe]);
    bytes[260..264].copy_from_slice(&[0xce, 0xed, 0x66, 0x66]);
    bytes[308..316].copy_from_slice(b"ADDEDAMI");
    bytes[333] = bytes[308..333]
        .iter()
        .fold(0u8, |sum, b| sum.wrapping_sub(*b).wrapping_sub(1));
    let game = file(root, "games/Core check.gb", bytes);
    let cfg = file(
        root,
        "test.cfg",
        r#"
video_driver = "null"
audio_driver = "null"
input_joypad_driver = "null"
config_save_on_exit = "false"
history_list_enable = "false"
pause_nonactive = "false"
"#,
    );
    let mut db = Store::open(&root.join("library.sqlite3")).unwrap();
    db.change(Change::AddFolder("retroarch".into(), root.join("games")))
        .unwrap();
    for id in ["gambatte", "mgba"] {
        db.change(Change::Match(
            game.clone(),
            Some(GameMatch {
                emulator: format!("retroarch:{id}"),
                system: "gb".into(),
            }),
        ))
        .unwrap();
        let lib = collect(root, Some(&mut db), vec![exe.clone()], vec![]);
        let index = lib
            .games
            .iter()
            .position(|g| g.path == game)
            .expect("install both test cores");
        let plan = lib.plan(index).unwrap();
        let mut command = plan.command().unwrap();
        let log = root.join(format!("{id}.log"));
        let mut child = command
            .args(["--max-frames=30", "-c"])
            .arg(&cfg)
            .args(["--verbose", "--log-file"])
            .arg(&log)
            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("RetroArch did not exit after 30 frames");
            }
            thread::sleep(Duration::from_millis(50));
        };
        let text = fs::read_to_string(log).unwrap();
        assert!(
            status.success()
                && text.contains(&format!("{id}_libretro.dll"))
                && text.contains("Geometry: 160x144")
                && text.contains("Unloading game"),
            "{text}"
        );
        println!(
            "{} loaded the test cartridge and exited successfully",
            plan.core.unwrap().name
        );
    }
}
