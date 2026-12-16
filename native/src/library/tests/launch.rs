use super::*;
use crate::library::launch::Plan;
use std::process::Command;

// Independent expectations, including Windows release filenames and flags.
// One game per profile goes through the real discovery and matching code.
#[rustfmt::skip]
const CASES: &[(&str, &str, &str, &[&str])] = &[
    ("dolphin", "Dolphin", "wbfs", &["-b", "-e"]),
    ("cemu", "Cemu", "rpx", &["-g"]),
    ("fceux", "FCEUX64", "nes", &[]),
    ("nestopia", "nestopia", "nes", &[]),
    ("punes", "puNES64", "nes", &[]),
    ("snes9x", "snes9x-x64", "sfc", &[]),
    ("bsnes", "bsnes", "smc", &[]),
    ("project64", "Project64", "z64", &[]),
    ("gopher64", "gopher64-windows-x86_64", "v64", &[]),
    ("rmg", "RMG", "n64", &[]),
    ("mgba", "mGBA", "gba", &[]),
    ("sameboy", "SameBoy", "gb", &[]),
    ("vbam", "visualboyadvance-m", "gbc", &[]),
    ("mesen", "Mesen", "sfc", &[]),
    ("melonds", "melonDS", "nds", &[]),
    ("azahar", "azahar-qt", "cci", &[]),
    ("duckstation", "duckstation-qt-x64-ReleaseLTCG", "chd", &["-batch", "--"]),
    ("pcsx2", "pcsx2-qt", "iso", &["-batch", "--"]),
    ("ppsspp", "PPSSPPWindows64", "cso", &[]),
    ("rpcs3", "RPCS3", "EBOOT.BIN", &["--no-gui"]),
    ("ares", "ares", "md", &[]),
    ("kronos", "Kronos", "chd", &["-a", "-i"]),
    ("ymir", "ymir-sdl3", "iso", &[]),
    ("flycast", "flycast", "cdi", &[]),
    ("redream", "redream", "chd", &[]),
    ("xemu", "xemu", "xiso", &["-dvd_path"]),
    ("xenia", "xenia", "iso", &[]),
    ("xeniacanary", "xenia_canary", "zar", &[]),
    ("stella", "Stella", "a26", &[]),
    ("altirra", "Altirra64", "a52", &[]),
    ("a7800", "a7800", "a78", &["a7800", "-cart"]),
    ("bigpemu", "BigPEmu", "j64", &[]),
];

fn profiles(mut verify: impl FnMut(Plan, Vec<String>)) {
    let dir = tempdir().unwrap();
    let mut tested = HashSet::new();
    for &(id, stem, ext, flags) in CASES {
        assert!(tested.insert(id));
        let root = dir.path().join(format!("{id} & tests"));
        let exe = file(&root, &format!("{stem}.exe"), []);
        file(&root, "portable.txt", []);
        file(&root, "portable/settings.xml", "<root/>");
        let path = match ext {
            "rpx" => "roms/Étoile & 星 (100%)/code/game.rpx".into(),
            "EBOOT.BIN" => "roms/Étoile & 星 (100%)/PS3_GAME/USRDIR/EBOOT.BIN".into(),
            _ => format!("roms/Étoile & 星 (100%).{ext}"),
        };
        let game = file(&root, &path.replace('/', "\\"), []);
        let lib = collect(&root, None, vec![exe.clone()], vec![]);
        assert_eq!(lib.games.len(), 1, "{id}");
        let plan = lib.plan(0).unwrap();
        assert_eq!(plan.emulator.id, id);
        assert_eq!(plan.executable, exe);
        assert_eq!(plan.game, game);
        let mut args: Vec<_> = flags.iter().map(|s| s.to_string()).collect();
        args.push(game.to_str().unwrap().into());
        verify(plan, args);
    }
    // RetroArch has dynamic core arguments and a separate recorder case.
    assert!(
        EMULATORS
            .iter()
            .all(|e| tested.contains(e.id) || e.id == "retroarch")
    );
}

#[test]
fn every_profile_selects_the_expected_executable_directory_and_arguments() {
    profiles(|plan, args| {
        let cmd = plan.command().unwrap();
        assert_eq!(cmd.get_program(), plan.executable);
        assert_eq!(cmd.get_current_dir(), plan.executable.parent());
        assert!(
            cmd.get_args().eq(args.iter().map(std::ffi::OsStr::new)),
            "{}",
            plan.emulator.id
        );
    });
}

#[test]
fn check_rejects_stale_matches_and_reports_the_missing_file() {
    let dir = tempdir().unwrap();
    let exe = file(dir.path(), "mGBA.exe", []);
    let game = file(dir.path(), "roms/Test.gba", []);
    let lib = scan_root(&dir);
    let mut plan = lib.plan(0).unwrap();
    plan.system = "ps2";
    assert!(plan.command().is_err());
    plan.system = "gba";
    plan.executable = file(dir.path(), "Dolphin.exe", []);
    assert!(plan.command().is_err());
    let plan = lib.plan(0).unwrap();
    fs::remove_file(game).unwrap();
    assert!(plan.check().unwrap_err().contains("Test.gba"));
    fs::remove_file(exe).unwrap();
    assert!(plan.check().unwrap_err().contains("mGBA.exe"));
}

#[test]
fn missing_or_malformed_tracks_block_launch_even_after_a_successful_check() {
    let dir = tempdir().unwrap();
    file(dir.path(), "flycast.exe", []);
    let track = file(dir.path(), "roms/Second track.raw", []);
    file(dir.path(), "roms/First.bin", []);
    let sheet = file(
        dir.path(),
        "roms/Disc.gdi",
        "2\n1 0 4 2352 First.bin 0\n2 123 0 2352 \"Second track.raw\" 0",
    );
    let lib = scan_root(&dir);
    let plan = lib.plan(0).unwrap();
    plan.check().unwrap();
    fs::remove_file(track).unwrap();
    assert!(plan.command().unwrap_err().contains("Second track.raw"));
    fs::write(sheet, "2\n1 0 4 2352 First.bin 0").unwrap();
    assert!(plan.command().is_err());
    let cue = file(
        dir.path(),
        "roms/Disc.cue",
        "FILE First.bin BINARY\nFILE \"First.bin",
    );
    assert!(tracks(&cue).unwrap().is_empty());
}

#[test]
fn custom_switches_cannot_consume_the_game_as_a_missing_value() {
    for (id, switch, value) in [
        ("retroarch", "-c", r"C:\My configs\game.cfg"),
        ("retroarch", "-C", "localhost"),
        ("retroarch", "--config", "alternate.cfg"),
        ("mgba", "-C", "fullscreen=0"),
        ("mgba", "--scale", "2"),
        ("snes9x", "-CONF", "snes9x.conf"),
        ("snes9x", "-cartB", "second.sfc"),
        ("dolphin", "-C", "Dolphin.Display.Fullscreen=True"),
    ] {
        let emulator = EMULATORS.iter().find(|e| e.id == id).unwrap();
        let mut settings = options::LaunchSettings {
            arguments: format!("{switch}\r\n  \n"),
            ..Default::default()
        };
        assert!(settings.flags(emulator).unwrap_err().contains("next line"));
        settings.arguments.push_str(value);
        assert_eq!(&settings.flags(emulator).unwrap()[..2], [switch, value]);
    }
    let ra = EMULATORS.iter().find(|e| e.id == "retroarch").unwrap();
    let settings = options::LaunchSettings {
        arguments: "--config=other.cfg\n--verbose".into(),
        ..Default::default()
    };
    assert_eq!(
        settings.flags(ra).unwrap(),
        ["--config=other.cfg", "--verbose"]
    );
}

#[test]
fn launch_flags_keep_file_switches_in_place_and_reject_unsafe_overrides() {
    let mut settings = options::LaunchSettings {
        fullscreen: Some(true),
        ..Default::default()
    };
    let emulator = |id| EMULATORS.iter().find(|e| e.id == id).unwrap();
    for (id, expected) in [
        ("mgba", vec!["-f"]),
        ("retroarch", vec!["-f"]),
        ("snes9x", vec!["-fullscreen"]),
        ("cemu", vec!["-f", "-g"]),
        (
            "dolphin",
            vec!["-C", "Dolphin.Display.Fullscreen=True", "-b", "-e"],
        ),
    ] {
        assert_eq!(settings.flags(emulator(id)).unwrap(), expected);
    }
    assert!(settings.flags(emulator("bsnes")).is_err());
    settings.fullscreen = Some(false);
    assert_eq!(
        settings.flags(emulator("mgba")).unwrap(),
        ["-C", "fullscreen=0"]
    );
    assert_eq!(
        settings.flags(emulator("cemu")).unwrap(),
        ["--fullscreen=false", "-g"]
    );
    assert!(settings.flags(emulator("snes9x")).is_err());
    settings.fast_boot = Some(false);
    settings.arguments = "-statefile\r\nC:\\My games\\星 & 100%.sav\n".into();
    for id in ["duckstation", "pcsx2"] {
        assert_eq!(
            settings.flags(emulator(id)).unwrap(),
            [
                "-nofullscreen",
                "-slowboot",
                "-statefile",
                r"C:\My games\星 & 100%.sav",
                "-batch",
                "--",
            ]
        );
    }
    settings.fast_boot = Some(true);
    assert_eq!(settings.flags(emulator("pcsx2")).unwrap()[1], "-fastboot");
    settings = Default::default();
    for invalid in [
        "--",
        "-L",
        "-Lother.dll",
        "-vL",
        "--libretro=other.dll",
        "--libretro",
        "bad\0value",
        "\"unneeded quotes\"",
        &"z".repeat(4097),
        &"-v\n".repeat(65),
    ] {
        settings.arguments = invalid.into();
        assert!(settings.flags(emulator("retroarch")).is_err(), "{invalid}");
    }
}

#[test]
fn steam_games_start_through_steam_with_their_app_id() {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path().join("Steam");
    let library = dir.path().join("Steam & games");
    let client = file(&steam, "steam.exe", []);
    file(
        &steam,
        "steamapps/libraryfolders.vdf",
        format!(
            r#""path"  "{}""#,
            library.display().to_string().replace('\\', r"\\")
        ),
    );
    let installed = |library: &Path, id: u32, name: &str| {
        file(
            library,
            &format!("steamapps/appmanifest_{id}.acf"),
            format!(
                "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"{name}\"\n\"installdir\" \"{name}\"\n}}"
            ),
        );
        fs::create_dir_all(library.join(r"steamapps\common").join(name)).unwrap();
    };
    installed(&library, 620, "Portal 2");
    // Left behind by a Steam that moved: no steam.exe, so not scanned.
    let old = dir.path().join("Old Steam");
    installed(&old, 400, "Portal");
    let collect = || {
        collect_with_stores(
            dir.path(),
            None,
            vec![],
            vec![],
            Stores {
                steam: vec![old.clone(), steam.clone()],
                ..Default::default()
            },
        )
    };
    let lib = collect();
    let game = &lib.games[..];
    assert_eq!(game.len(), 1);
    assert_eq!(
        (game[0].name.as_str(), game[0].system),
        ("Portal 2", "steam")
    );
    // No cover source knows Steam games, so nothing is looked up.
    assert!(crate::art::local(&game[0], &lib.covers, None).1.is_none());
    let command = lib.command(0).unwrap();
    assert_eq!(command.get_program(), client);
    assert_eq!(command.get_current_dir(), Some(steam.as_path()));
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["-- steam://rungameid/620"]
    );
    // Without the client nothing could start them.
    fs::remove_file(&client).unwrap();
    assert!(collect().games.is_empty());
}

#[test]
fn steam_games_that_share_a_folder_keep_their_own_choices() {
    let dir = tempfile::tempdir().unwrap();
    let steam = dir.path().join("Steam");
    file(&steam, "steam.exe", []);
    let folder = steam.join(r"steamapps\common\Half-Life");
    fs::create_dir_all(&folder).unwrap();
    for (id, name) in [(10, "Counter-Strike"), (70, "Half-Life")] {
        file(
            &steam,
            &format!("steamapps/appmanifest_{id}.acf"),
            format!(
                "\"AppState\"\n{{\n\"appid\" \"{id}\"\n\"name\" \"{name}\"\n\"installdir\" \"Half-Life\"\n}}"
            ),
        );
    }
    let path = dir.path().join("library.sqlite3");
    let image = file(
        dir.path(),
        "cover.png",
        include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png"),
    );
    let titled = |title: &str| Edits {
        title: Some(title.into()),
        ..Default::default()
    };
    // Each scan opens the library again, like a restart. Games by app ID.
    let scan = || {
        let stores = Stores {
            steam: vec![steam.clone()],
            ..Default::default()
        };
        let mut db = Store::open(&path).unwrap();
        let mut lib = collect_with_stores(dir.path(), Some(&mut db), vec![], vec![], stores);
        assert_eq!(lib.games.len(), 2);
        lib.games.sort_by_key(|game| game.saved_as());
        lib.games
    };
    let names = |games: &[Game]| [games[0].name.clone(), games[1].name.clone()];

    let games = scan();
    let db = Store::open(&path).unwrap();
    db.save_edit(&games[0].saved_as(), &titled("CS")).unwrap();
    db.save_edit(&games[1].saved_as(), &titled("HL")).unwrap();
    db.set_cover(&games[1].saved_as(), Some(&image)).unwrap();
    assert_eq!(names(&scan()), ["CS", "HL"]);
    assert!(db.cover(&games[0].saved_as()).is_none());
    assert!(db.cover(&games[1].saved_as()).is_some());
    // Reset edits stay reset.
    db.save_edit(&games[0].saved_as(), &Edits::default())
        .unwrap();
    assert_eq!(names(&scan()), ["Counter-Strike", "HL"]);
}

#[test]
fn epic_games_start_through_the_launcher_with_their_ids() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = file(dir.path(), "Launcher/EpicGamesLauncher.exe", []);
    let data = dir.path().join("Data");
    let game = dir.path().join("Games/Fortnite");
    let exe = file(&game, "Fortnite.exe", []);
    let manifest = |app: &str, main: &str| {
        serde_json::json!({
            "DisplayName": app,
            "AppName": app,
            "MainGameAppName": main,
            "CatalogNamespace": "fn",
            "CatalogItemId": format!("{app}Item"),
            "InstallLocation": game,
            "LaunchExecutable": "Fortnite.exe",
        })
        .to_string()
    };
    file(&data, "Manifests/A.item", manifest("Fortnite", "Fortnite"));
    // An add-on in the same folder.
    file(
        &data,
        "Manifests/B.item",
        manifest("SaveTheWorld", "Fortnite"),
    );
    let url = "https://cdn1.epicgames.com/item/fn/tall";
    file(
        &data,
        "Catalog/catcache.bin",
        base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            serde_json::json!([{"namespace": "fn", "id": "FortniteItem",
                "keyImages": [{"type": "DieselGameBoxTall", "url": url}]}])
            .to_string(),
        ),
    );
    let lib = collect_with_stores(
        dir.path(),
        None,
        vec![],
        vec![],
        Stores {
            epic: Some((launcher.clone(), data)),
            ..Default::default()
        },
    );
    let games = &lib.games[..];
    assert_eq!(games.len(), 1);
    assert_eq!(
        (games[0].name.as_str(), games[0].system),
        ("Fortnite", "epic")
    );
    assert!(matches!(&games[0].runner, Runner::Store { icon, .. } if *icon == Some(exe)));
    let lookup = crate::art::local(&games[0], &lib.covers, None).1.unwrap();
    assert_eq!(
        (lookup.key.as_deref(), lookup.url.as_deref()),
        (
            Some(format!("epic-FortniteItem-{:08x}", crc32fast::hash(url.as_bytes())).as_str()),
            Some(url)
        )
    );
    let command = lib.command(0).unwrap();
    assert_eq!(command.get_program(), launcher);
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["com.epicgames.launcher://apps/fn%3AFortniteItem%3AFortnite?action=launch&silent=true"]
    );
}

#[test]
fn gog_games_start_their_own_exe_with_galaxys_art() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Office Party");
    let exe = file(&folder, "OfficeParty.exe", []);
    let art = dir.path().join("webcache");
    let cover = file(&art, r"1\gog\7\a_glx_vertical_cover.webp", []);
    let icon = file(&art, r"1\gog\7\a_glx_square_icon_v2.webp", []);
    let found = |id| crate::gog::Game {
        id,
        name: "Office Party".into(),
        folder: folder.clone(),
        program: Program {
            target: exe.clone(),
            arguments: "-windowed".into(),
            start_in: Some(folder.clone()),
        },
    };
    let collect = |id| {
        collect_with_stores(
            dir.path(),
            None,
            vec![],
            vec![],
            Stores {
                gog: vec![found(id)],
                gog_art: vec![art.join("1")],
                ..Default::default()
            },
        )
    };
    let lib = collect(7);
    let game = &lib.games[0];
    assert_eq!((game.name.as_str(), game.system), ("Office Party", "gog"));
    assert_eq!(game.custom, [cover]);
    assert!(matches!(&game.runner, Runner::Store { icon: Some(i), .. } if *i == icon));
    // Covers come only from Galaxy's cache.
    assert!(crate::art::local(game, &lib.covers, None).1.is_none());
    let command = lib.command(0).unwrap();
    assert_eq!(command.get_program(), exe);
    assert_eq!(command.get_current_dir(), Some(folder.as_path()));
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["-windowed"]);
    // Without Galaxy's art, the icon is the game's .exe.
    let lib = collect(8);
    assert!(lib.games[0].custom.is_empty());
    assert!(matches!(&lib.games[0].runner, Runner::Store { icon: Some(i), .. } if *i == exe));
}

#[test]
fn riot_games_start_through_the_riot_client() {
    let dir = tempfile::tempdir().unwrap();
    let client = file(dir.path(), r"Riot Client\RiotClientServices.exe", []);
    let folder = dir.path().join(r"VALORANT\live");
    fs::create_dir_all(&folder).unwrap();
    let game = crate::riot::Game {
        name: "VALORANT".into(),
        folder: folder.clone(),
        icon: None,
        product: "valorant".into(),
        patchline: "live".into(),
    };
    let lib = collect_with_stores(
        dir.path(),
        None,
        vec![],
        vec![],
        Stores {
            riot: Some((client.clone(), vec![game])),
            ..Default::default()
        },
    );
    let found = &lib.games[0];
    assert_eq!(
        (found.name.as_str(), found.system, &found.path),
        ("VALORANT", "riot", &folder)
    );
    let lookup = crate::art::local(found, &lib.covers, None).1.unwrap();
    assert_eq!(
        (lookup.key.as_deref(), lookup.url.as_deref()),
        (Some("riot-valorant-live"), None)
    );
    let command = lib.command(0).unwrap();
    assert_eq!(command.get_program(), client);
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["--launch-product=valorant --launch-patchline=live"]
    );
}

#[test]
fn microsoft_store_games_start_through_explorer_by_app_id() {
    let dir = tempfile::tempdir().unwrap();
    let explorer = file(dir.path(), "explorer.exe", []);
    let mut store = Store::open(&dir.path().join("library.sqlite3")).unwrap();
    let link = r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft";
    let edits = Edits {
        favorite: Some(true),
        ..Default::default()
    };
    store.save_edit(Path::new(link), &edits).unwrap();
    let game = crate::microsoft::Game {
        name: "Minecraft Launcher".into(),
        app: "Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft".into(),
        icon: None,
        store_id: Some("9PGW18NPBZV5".into()),
    };
    let lib = collect_with_stores(
        dir.path(),
        Some(&mut store),
        vec![],
        vec![],
        Stores {
            microsoft: Some((explorer.clone(), vec![game])),
            ..Default::default()
        },
    );
    let found = &lib.games[0];
    assert_eq!(
        (found.name.as_str(), found.system, found.favorite),
        ("Minecraft Launcher", "microsoft", true)
    );
    let lookup = crate::art::local(found, &lib.covers, None).1.unwrap();
    assert_eq!(
        (lookup.key.as_deref(), lookup.url.as_deref()),
        (Some("microsoft-9PGW18NPBZV5"), None)
    );
    let command = lib.command(0).unwrap();
    assert_eq!(command.get_program(), explorer);
    assert_eq!(command.get_args().collect::<Vec<_>>(), [link]);
}

#[test]
#[ignore = "compiles and runs a temporary Windows argument recorder"]
fn windows_launch_profiles() {
    let dir = tempdir().unwrap();
    let recorder = dir.path().join("recorder.exe");
    let status = Command::new("rustc")
        .arg("src/library/tests/recorder.rs")
        .arg("-o")
        .arg(&recorder)
        .status()
        .unwrap();
    assert!(status.success());
    profiles(|plan, args| {
        fs::copy(&recorder, &plan.executable).unwrap();
        plan.start().unwrap();
        let folder = plan.executable.parent().unwrap();
        let record = fs::read_to_string(folder.join("received.txt")).unwrap();
        let mut lines = record.lines();
        assert_eq!(Path::new(lines.next().unwrap()), folder);
        assert_eq!(lines.collect::<Vec<_>>(), args, "{}", plan.emulator.id);
        if plan.emulator.id == "mgba" {
            file(folder, "fail", []);
            let error = plan.start().unwrap_err();
            assert!(error.contains("mGBA") && error.contains("17"), "{error}");
        } else if plan.emulator.id == "dolphin" {
            file(folder, "stay-open", []);
            plan.start().unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !folder.join("finished").exists() {
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    });
    // Explorer's error exit still means the game was opened.
    let mut lib = Library::default();
    for name in ["explorer.exe", "game.exe"] {
        let exe = file(dir.path(), name, []);
        fs::copy(&recorder, &exe).unwrap();
        let program = Program {
            target: exe.clone(),
            arguments: String::new(),
            start_in: None,
        };
        let runner = Runner::Program(program.into());
        lib.games
            .push(Game::listed(exe, name.into(), runner, "programs"));
    }
    let fail = file(dir.path(), "fail", []);
    assert!(lib.plan(0).unwrap().start().is_ok());
    assert!(lib.plan(1).unwrap().start().is_err());
    fs::remove_file(fail).unwrap();
    let steam = dir.path().join("Steam");
    let library = dir.path().join("Steam & games");
    file(
        &steam,
        "steamapps/libraryfolders.vdf",
        format!(
            r#""path"  "{}""#,
            library.display().to_string().replace('\\', r"\\")
        ),
    );
    let folder = library.join(r"steamapps\common\RetroArch");
    let exe = file(&folder, "retroarch.exe", []);
    file(&folder, "retroarch.cfg", []);
    fs::copy(&recorder, &exe).unwrap();
    let core = file(&folder, r"cores\mgba_libretro.dll", []);
    let game = file(&folder, r"roms\Étoile & 星.gba", []);
    let mut lib = collect(&folder, None, config::steam_retroarch([steam]), vec![]);
    lib.games[0].launch.fullscreen = Some(true);
    lib.games[0].launch.arguments = "--verbose".into();
    lib.plan(0).unwrap().start().unwrap();
    assert_eq!(
        fs::read_to_string(folder.join("received.txt")).unwrap(),
        format!(
            "{}\n-L\n{}\n-f\n--verbose\n{}",
            folder.display(),
            core.display(),
            game.display()
        )
    );
    let folder = dir.path().join("Playlist");
    file(&folder, "portable.txt", []);
    fs::copy(&recorder, folder.join("duckstation-qt.exe")).unwrap();
    file(&folder, "roms/Start.chd", []);
    let second = file(&folder, r"roms\Part 2.chd", []);
    let list = file(&folder, r"roms\Étoile & 星.m3u", "Start.chd\nPart 2.chd");
    let mut lib = collect(&folder, None, vec![], vec![folder.clone()]);
    lib.games[0].launch.fullscreen = Some(false);
    lib.games[0].launch.fast_boot = Some(true);
    for (disc, expected) in [(None, list), (Some(1), second)] {
        lib.games[0].start_disc = disc;
        lib.plan(0).unwrap().start().unwrap();
        let log = fs::read_to_string(folder.join("received.txt")).unwrap();
        assert_eq!(
            log,
            format!(
                "{}\n-nofullscreen\n-fastboot\n-batch\n--\n{}",
                folder.display(),
                expected.display()
            )
        );
    }
    let folder = dir.path().join("Archives");
    file(&folder, "portable.txt", []);
    fs::copy(&recorder, folder.join("mGBA.exe")).unwrap();
    let direct = archives::pack(&folder, "roms/Single.zip", &[("A.gba", "direct")]);
    archives::pack(
        &folder,
        "roms/Pack.7z",
        &[("B.gba", "first"), ("Set/C & 星.gba", "selected")],
    );
    let mut db = Store::open(&dir.path().join("library.sqlite3")).unwrap();
    let lib = collect(&folder, Some(&mut db), vec![], vec![folder.clone()]);
    let received = || {
        let log = fs::read_to_string(folder.join("received.txt")).unwrap();
        PathBuf::from(log.lines().nth(1).unwrap())
    };
    lib.plan(0).unwrap().start().unwrap();
    assert_eq!(received(), direct);
    let plan = lib.plan(2).unwrap();
    let fail = file(&folder, "fail", []);
    assert!(plan.start().unwrap_err().contains("17"));
    let staged = received();
    assert!(staged.starts_with(dir.path().join("roms")));
    assert_eq!(staged.file_name().unwrap(), "C & 星.gba");
    assert!(!staged.parent().unwrap().exists());
    fs::remove_file(fail).unwrap();
    file(&folder, "stay-open", []);
    plan.start().unwrap();
    assert_eq!(received(), staged);
    assert_eq!(fs::read(&staged).unwrap(), b"selected");
    let deadline = Instant::now() + Duration::from_secs(5);
    while staged.exists() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(folder.join("finished").exists());
    // The receiver starts first but only gets the path after the sender exits.
    use std::io::Write;
    fs::remove_file(folder.join("stay-open")).unwrap();
    let mut receiver = Command::new(&plan.executable)
        .arg("--receive")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    plan.start().unwrap();
    assert_eq!(received(), staged);
    assert_eq!(fs::read(&staged).unwrap(), b"selected");
    let root = dir.path().join("roms");
    archive::cleanup(&root);
    assert!(staged.exists());
    let marker = staged.parent().unwrap().with_added_extension("json");
    fs::File::options()
        .write(true)
        .open(marker)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    archive::cleanup(&root);
    writeln!(receiver.stdin.take().unwrap(), "{}", received().display()).unwrap();
    assert!(receiver.wait().unwrap().success());
    assert_eq!(fs::read(folder.join("loaded")).unwrap(), b"selected");
    archive::sweep(&root, || Some(HashSet::new()));
    assert!(!staged.exists());
    println!(
        "Checked {} standalone profiles, RetroArch, a failed startup, playlists, \
         discs, direct and extracted archives",
        CASES.len()
    );
}

fn added_program(name: &str, added: &str, target: &str) -> Game {
    let program = Program {
        target: target.into(),
        arguments: String::new(),
        start_in: None,
    };
    let runner = Runner::Program(Arc::new(program));
    Game::listed(added.into(), name.into(), runner, "pc")
}

#[test]
fn known_ports_look_up_the_console_game_they_came_from() {
    const PLAY: &str = r"C:\Games\Play.exe";
    let unleashed = Some("sonic unleashed");
    let sonic_06 = Some("sonic the hedgehog");
    let shadow = Some("shadow the hedgehog");
    let sonic_3 = Some("sonic the hedgehog 3");
    let majora = Some("the legend of zelda majora s mask");
    let ocarina = Some("the legend of zelda ocarina of time");
    for (name, added, target, expected) in [
        // Every name the README gives.
        ("Unleashed Recompiled", PLAY, PLAY, unleashed),
        ("Marathon Recompiled", PLAY, PLAY, sonic_06),
        ("Sonic Project-06", PLAY, PLAY, sonic_06),
        ("Shadow Recomp", PLAY, PLAY, shadow),
        ("Sonic 3 A.I.R.", PLAY, PLAY, sonic_3),
        ("2 Ship 2 Harkinian", PLAY, PLAY, majora),
        ("Zelda 64: Recompiled", PLAY, PLAY, majora),
        ("Ship of Harkinian", PLAY, PLAY, ocarina),
        ("sm64coopdx", PLAY, PLAY, Some("super mario 64")),
        // A renamed card still goes by its shortcut, then by its target.
        ("Renamed", r"C:\Links\P-06.lnk", PLAY, sonic_06),
        (
            "Renamed",
            r"C:\Links\Play.lnk",
            r"C:\Games\UnleashedRecomp.exe",
            unleashed,
        ),
        // The card's name wins over both.
        (
            "Ship of Harkinian",
            r"C:\Links\P-06.lnk",
            r"C:\Games\UnleashedRecomp.exe",
            ocarina,
        ),
        // Only whole words count, and other programs are never looked up.
        ("Sohail 06", r"C:\Games\Chap06.exe", PLAY, None),
        ("Discord", PLAY, PLAY, None),
    ] {
        let mut game = added_program(name, added, target);
        game.system = "programs";
        let lookup = crate::art::local(&game, Path::new(r"C:\No covers"), None).1;
        let found = lookup.as_ref().map(|lookup| lookup.name.as_str());
        assert_eq!(found, expected, "{name}, {added}, {target}");
    }

    // A store's game keeps to its store, whatever it is called.
    let mut game = added_program("Ship of Harkinian", PLAY, PLAY);
    let Runner::Program(client) = game.runner.clone() else {
        unreachable!()
    };
    game.runner = Runner::Store {
        client,
        icon: None,
        cover: None,
    };
    let (cover, lookup) = crate::art::local(&game, Path::new(r"C:\No covers"), None);
    assert!(cover.is_none() && lookup.is_none());
}

#[test]
fn other_pc_games_look_up_steam_by_the_cards_name() {
    const FORCES: &str = r"C:\Games\Sonic Forces.exe";
    let lookup = |game: &Game| crate::art::local(game, Path::new(r"C:\No covers"), None).1;
    let mut game = added_program("God of War: Ragnarök", FORCES, FORCES);
    let found = lookup(&game).unwrap();
    assert_eq!(
        (found.system, found.key, found.name.as_str()),
        ("steam", None, "god of war ragnarok")
    );
    // A port keeps its console cover.
    let port = lookup(&added_program("Ship of Harkinian", FORCES, FORCES));
    assert_eq!(port.unwrap().system, "n64");
    // Names that can't be searched offer no retry.
    for name in ["影廊".to_owned(), "a".repeat(121)] {
        assert!(lookup(&added_program(&name, FORCES, FORCES)).is_none());
    }
    // Moved to Programs, its name stays on this PC.
    game.system = "programs";
    assert!(lookup(&game).is_none());
}

#[test]
fn ports_reuse_covers_the_old_app_downloaded() {
    let dir = tempdir().unwrap();
    let (legacy, native) = (dir.path().join("old"), dir.path().join("native"));
    file(
        &legacy,
        "n64-~super mario 64.jpg",
        include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png"),
    );
    let game = added_program("sm64coopdx", r"C:\Games\Play.exe", r"C:\Games\Play.exe");
    let (cover, lookup) = crate::art::local(&game, &legacy, Some(&native));
    assert!(cover.is_some() && lookup.is_none());
    assert!(native.join("covers/n64-~super mario 64.png").is_file());
}

#[test]
fn a_folder_path_too_long_to_start_from_is_explained() {
    let dir = tempdir().unwrap();
    let deep = dir.path().join("d".repeat(130)).join("e".repeat(130));
    let exe = file(&deep, "mGBA.exe", []);
    file(&deep, r"roms\Game.gba", []);
    let mut lib = collect(&deep, None, vec![exe.clone()], vec![]);
    assert_eq!(lib.games.len(), 1);
    let program = Program {
        target: exe.clone(),
        arguments: String::new(),
        start_in: None,
    };
    let runner = Runner::Program(program.into());
    lib.games
        .push(Game::listed(exe, "Tool".into(), runner, "programs"));
    for game in 0..2 {
        let error = lib.plan(game).unwrap().start().unwrap_err();
        assert!(error.contains("too long"), "{error}");
    }
}
