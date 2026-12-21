use super::*;
use serde_json::json;
use tempfile::{TempDir, tempdir};

mod archives;
mod dolphin;
mod imports;
mod launch;
mod mixed;
mod persistence;
mod retroarch;
mod sets;

fn file(root: &Path, relative: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

fn scan_root(dir: &TempDir) -> Library {
    collect(dir.path(), None, vec![], vec![dir.path().to_owned()])
}

#[test]
fn recognizes_windows_builds_and_rejects_lookalikes() {
    for (name, id) in [
        ("DOLPHIN.EXE", "dolphin"),
        ("duckstation-qt-x64-ReleaseLTCG.exe", "duckstation"),
        ("PCSX2-qt.exe", "pcsx2"),
        ("snes9x-x64.exe", "snes9x"),
        ("xenia_canary.exe", "xeniacanary"),
    ] {
        assert_eq!(catalog::identify(Path::new(name)).unwrap().id, id);
    }
    for name in [
        "dolphin.exe.cmd",
        "mgba.bat",
        "snes9x-installer.exe",
        "PPSSPPWindows64Setup.exe",
        "duckstation-qt-x64-installer.exe",
        "pcsx2-qt-updater.exe",
        "gopher64-uninstall.exe",
        "ymir-crashreporter.exe",
        "game.exe",
    ] {
        assert!(catalog::identify(Path::new(name)).is_none());
    }
    let systems: HashSet<_> = EMULATORS.iter().flat_map(|e| e.systems).collect();
    assert_eq!(systems.len(), 24);
    assert!(systems.iter().all(|s| catalog::system_name(s) != "Other"));
    assert_eq!(EMULATORS.len(), 33);
    assert_eq!(
        catalog::identify(Path::new("RetroArch.exe")).unwrap().id,
        "retroarch"
    );
    assert!(catalog::identify(Path::new("retroarch_debug.exe")).is_none());
}

#[test]
fn disc_numbers_survive_renaming() {
    let path = Path::new("Game (USA) (Disc 2) [v2].cue");
    assert_eq!(catalog::title(path, ""), "Game (Disc 2)");
    assert_eq!(catalog::title(path, "Renamed"), "Renamed (Disc 2)");
    assert_eq!(catalog::title(path, "My Disc 2"), "My Disc 2");
}

#[test]
fn file_names_read_as_titles_but_given_names_stay() {
    let title = |file: &str| catalog::title(Path::new(file), "");
    assert_eq!(title("Super_Mario_World.sfc"), "Super Mario World");
    assert_eq!(title("Super.Mario.World.sfc"), "Super Mario World");
    assert_eq!(title("F.E.A.R.exe"), "F.E.A.R");
    assert_eq!(title("Dr.Mario.nes"), "Dr.Mario");
    assert_eq!(
        title("Legend of Zelda, The - A Link to the Past (USA).sfc"),
        "The Legend of Zelda - A Link to the Past"
    );
    assert_eq!(title("Bug's Life, A (USA).n64"), "A Bug's Life");
    assert_eq!(title("Sonic  Adventure.cdi"), "Sonic Adventure");
    assert_eq!(
        title("Final_Fantasy_VII (Disc 2).cue"),
        "Final Fantasy VII (Disc 2)"
    );
    assert_eq!(title("Smash_Remix_1.5.2.z64"), "Smash Remix 1.5.2");
    assert_eq!(title("Mega_Man_X_v1.1 (USA).sfc"), "Mega Man X v1.1");
    // What the user named it is theirs.
    let given = catalog::title(Path::new("Legend of Zelda, The.sfc"), "Zelda_Run, The");
    assert_eq!(given, "Zelda_Run, The");
}

#[test]
fn names_the_old_app_copied_from_files_are_tidied_but_renames_kept() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let rmg = file(root, "RMG.exe", []);
    let remix = file(root, "roms/Smash_Remix_1.5.2.z64", []);
    let zelda = file(
        root,
        "roms/Legend of Zelda, The - Ocarina of Time (USA).z64",
        [],
    );
    let smash = file(root, "roms/Super Smash Bros. (USA).z64", []);
    let fear = file(root, "roms/F.E.A.R.z64", []);
    file(root, "emulators.json", json!({"rmg":rmg}).to_string());
    // As the old app saved them: the file's name, tags removed, unless renamed.
    let json = json!([
        {"name":"Smash_Remix_1.5.2","target":remix,"emulator":"rmg"},
        {"name":"Legend of Zelda, The - Ocarina of Time","target":zelda,"emulator":"rmg"},
        {"name":"Smash_Bros, The","target":smash,"emulator":"rmg"},
        {"name":"F.E.A.R","target":fear,"emulator":"rmg"}
    ])
    .to_string();
    let library = file(root, "library.json", &json);
    let lib = scan_root(&dir);
    let name = |path: &Path| &lib.games.iter().find(|g| g.path == path).unwrap().name;
    assert_eq!(name(&remix), "Smash Remix 1.5.2");
    assert_eq!(name(&zelda), "The Legend of Zelda - Ocarina of Time");
    assert_eq!(name(&smash), "Smash_Bros, The");
    assert_eq!(name(&fear), "F.E.A.R");
    // Read, never rewritten.
    assert_eq!(fs::read_to_string(library).unwrap(), json);
    assert!(remix.exists());
}

#[test]
fn respects_recursion_and_xml_entities() {
    assert_eq!(
        config::parse(
            "dolphin",
            "[General]\nISOPath0=One\nISOPaths=2\nISOPath1=Two\nRecursiveISOPaths=True\n[Other]\nISOPath2=Bad"
        ),
        vec![(PathBuf::from("One"), true), (PathBuf::from("Two"), true)]
    );
    for name in ["duckstation", "pcsx2"] {
        assert_eq!(
            config::parse(name, "[GameList]\nPaths=A\nPaths=B\nRecursivePaths=C"),
            vec![
                (PathBuf::from("A"), false),
                (PathBuf::from("B"), false),
                (PathBuf::from("C"), true)
            ]
        );
    }
    assert_eq!(
        config::parse(
            "cemu",
            "<root><GamePaths><Entry>A &amp; B</Entry></GamePaths><Entry>Bad</Entry></root>"
        ),
        vec![(PathBuf::from("A & B"), true)]
    );
}

#[test]
fn finds_portable_emulator_and_keeps_launch_arguments_separate() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let exe = file(root, "Emu folder/Dolphin.exe", []);
    file(root, "Emu folder/portable.txt", []);
    let game = file(root, r"My games\Space & stars (USA).wbfs", []);
    file(root, "My games/Nested/Omitted.wbfs", []);
    file(root, "My games/Omitted.sfc", []);
    file(
        root,
        "Emu folder/User/Config/Dolphin.ini",
        format!(
            "[General]\nISOPath0={}\nISOPath1=relative\n",
            game.parent().unwrap().display()
        ),
    );
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 1);
    assert!(lib.installs[0].automatic);
    assert_eq!(lib.games[0].name, "Space & stars");
    let cmd = lib.command(0).unwrap();
    assert_eq!(cmd.get_program(), exe);
    assert_eq!(cmd.get_current_dir(), exe.parent());
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        ["-b", "-e", game.to_str().unwrap()]
    );
    fs::remove_file(game).unwrap();
    assert!(lib.command(0).is_err());
    assert!(lib.command(1).is_err());
}

#[test]
fn imports_only_games_and_preserves_user_choices_without_writes() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "first/Snes9x.exe", []);
    let chosen = file(root, "second/Snes9x.exe", []);
    let game = file(root, "second/roms/game.sfc", []);
    let hidden = file(root, "second/roms/hidden.sfc", []);
    file(root, "second/roms/removed.smc", []);
    file(root, "emulators.json", json!({"snes9x":chosen}).to_string());
    let json = json!([
        {"name":"Renamed game","target":game,"emulator":"snes9x","args":"--ignore","favorite":true,"id":"../bad","cover":"1"},
        {"target":hidden,"emulator":"snes9x","hidden":true},
        {"target":chosen,"name":"Desktop program"}
    ]).to_string();
    let library = file(root, "library.json", &json);
    file(root,"gamefolders.json",json!([{"emulator":"snes9x","path":game.parent().unwrap(),"recursive":true,"removed":["removed.smc"]}]).to_string());
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 2);
    assert_eq!(lib.games.iter().filter(|g| g.hidden).count(), 1);
    let visible = lib.games.iter().find(|g| !g.hidden).unwrap();
    assert_eq!(visible.name, "Renamed game");
    assert!(visible.favorite);
    assert!(visible.custom.is_empty());
    assert!(!lib.installs[0].automatic);
    assert_eq!(lib.command(0).unwrap().get_program(), chosen);
    assert_eq!(lib.command(0).unwrap().get_args().count(), 1);
    assert_eq!(fs::read_to_string(library).unwrap(), json);
}

#[test]
fn skips_bios_and_tracks_then_rechecks_before_launch() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "duckstation-qt.exe", []);
    file(root, "settings.ini", "[GameList]");
    file(root, "roms/BIOS.bin", vec![0; 512 * 1024]);
    let track = file(root, "roms/Game (Track 1).bin", []);
    let sheet = file(root, "roms/Game.cue", "FILE \"Game (Track 1).bin\" BINARY");
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].path, sheet);
    assert!(lib.command(0).is_ok());
    fs::remove_file(track).unwrap();
    assert!(lib.command(0).is_err());
    fs::write(sheet, "FILE \"../outside.bin\" BINARY").unwrap();
    assert!(lib.command(0).is_err());
}

#[test]
fn downloaded_legacy_covers_repair_the_native_cache_and_survive_offline() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "mGBA.exe", []);
    let mut bytes = [0; 176];
    bytes[172..].copy_from_slice(b"TEST");
    let game = file(root, "roms/Game.gba", bytes);
    let lib = scan_root(&dir);
    let sample = include_bytes!("../../../src/assets/branding/Addedami-Pearl.png");
    let legacy = file(root, "covers/gba-TEST.jpg", sample);
    let native = root.join("native");
    let cached = file(&native, "covers/gba-TEST.png", b"incomplete");
    let read = || crate::art::local(&lib.games[0], &lib.covers, Some(&native));
    assert!(read().0.is_some());
    assert_eq!(fs::read(&legacy).unwrap(), sample);
    let saved = fs::read(&cached).unwrap();
    assert!(crate::art::decode(&saved).is_some());
    fs::remove_file(legacy).unwrap();
    let (cover, lookup) = read();
    assert!(cover.is_some() && lookup.is_none());
    let adjacent = game.with_extension("png");
    image::RgbImage::new(7, 9).save(&adjacent).unwrap();
    assert_eq!(read().0.unwrap().size, [7, 9]);
    assert_eq!(fs::read(&cached).unwrap(), saved);
    fs::remove_file(cached).unwrap();
    assert_eq!(read().0.unwrap().size, [7, 9]);
    fs::remove_file(adjacent).unwrap();
    assert!(read().1.is_some());
}

#[test]
fn classifies_dolphin_discs_and_loads_cached_cover() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "Dolphin.exe", []);
    file(root, "portable.txt", []);
    let mut bytes = [0u8; 32];
    bytes[..6].copy_from_slice(b"TEST01");
    bytes[28..].copy_from_slice(&0xc2339f3du32.to_be_bytes());
    file(root, "roms/Disc.iso", bytes);
    file(root, "roms/Unidentified.iso", []);
    file(
        root,
        "covers/TEST01.jpg",
        include_bytes!("../../../src/assets/branding/Addedami-Pearl.png"),
    );
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].system, "gamecube");
    assert_eq!(lib.issues.len(), 1);
    assert!(
        crate::art::local(&lib.games[0], &lib.covers, None)
            .0
            .is_some()
    );
}

#[test]
fn folder_limits_and_unreadable_profile_do_not_block_other_games() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "library.json", "bad");
    file(root, "mGBA.exe", []);
    file(root, "games/1/2/3/Visible.GBA", []);
    file(root, "games/1/2/3/4/Too deep.gb", []);
    let lib = scan_root(&dir);
    assert_eq!(lib.issues.len(), 1);
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].system, "gba");
}

#[test]
#[ignore = "creates 10,000 temporary game files for a local performance check"]
fn large_scan() {
    let dir = tempdir().unwrap();
    file(dir.path(), "mGBA.exe", []);
    let games = dir.path().join("roms");
    fs::create_dir(&games).unwrap();
    for index in 0..10_000 {
        fs::write(games.join(format!("Game {index} (USA).gba")), []).unwrap();
    }
    let start = Instant::now();
    let lib = scan_root(&dir);
    let scan = start.elapsed();
    assert_eq!(lib.games.len(), 10_000);
    let start = Instant::now();
    let count = lib
        .games
        .iter()
        .filter(|g| g.search.contains("game 99"))
        .count();
    let search = start.elapsed();
    assert_eq!(count, 111);
    println!("10,000 cartridge files, scan {scan:?}, title lookup {search:?}");
}

#[test]
fn your_order_puts_new_games_last_and_keeps_the_place_of_missing_ones() {
    let ids = |names: &str| names.chars().map(String::from).collect::<Vec<_>>();
    // x, y and z are hidden or on an unplugged drive.
    for (old, shown, expected) in [
        ("", "ba", "ba"),
        ("abc", "cab", "cab"),
        ("xaybz", "ba", "xbzay"),
        ("axyb", "bca", "bcaxy"),
        ("xy", "a", "xya"),
    ] {
        assert_eq!(rearranged(&ids(old), ids(shown)), ids(expected), "{old}");
    }

    let dir = tempdir().unwrap();
    file(dir.path(), "mGBA.exe", []);
    let paths = ["A", "B", "C"].map(|n| file(dir.path(), &format!("roms/{n}.gba"), []));
    let mut lib = scan_root(&dir);
    let view = "All games".to_owned();
    lib.view_sorts
        .insert(view.clone(), crate::store::ViewSort::Own);
    let mut games = vec![0, 1, 2];
    lib.arrange(&view, &mut games);
    assert_eq!(games, [0, 1, 2]);
    lib.view_orders.insert(view.clone(), vec![key(&paths[2])]);
    lib.arrange(&view, &mut games);
    assert_eq!(games, [2, 0, 1]);
}

#[test]
fn steam_games_that_share_a_folder_keep_their_own_places() {
    let steam = |name: &str, id: u32| {
        let client = Arc::new(Program {
            target: r"C:\Steam\steam.exe".into(),
            arguments: format!("-- steam://rungameid/{id}"),
            start_in: None,
        });
        let runner = Runner::Store {
            client,
            icon: None,
            cover: None,
        };
        let folder = r"C:\Steam\steamapps\common\Half-Life";
        Game::listed(folder.into(), name.into(), runner, "steam")
    };
    let mut lib = Library {
        games: vec![
            steam("Counter-Strike", 10),
            steam("Half-Life", 70),
            steam("Opposing Force", 50),
        ],
        ..Default::default()
    };
    let view = "All games".to_owned();
    let order = [1, 2, 0]
        .map(|i: usize| key(&lib.games[i].saved_as()))
        .to_vec();
    lib.view_sorts
        .insert(view.clone(), crate::store::ViewSort::Own);
    lib.view_orders.insert(view.clone(), order);
    let mut games = vec![0, 1, 2];
    lib.arrange(&view, &mut games);
    assert_eq!(games, [1, 2, 0]);
}

#[test]
fn broken_unicode_names_stay_separate_games() {
    use std::os::windows::ffi::OsStringExt;
    let dir = tempdir().unwrap();
    let exe = file(dir.path(), "mGBA.exe", []);
    file(dir.path(), "roms\\É \u{fffd}.gba", []);
    for half in [0xd800, 0xd801] {
        let name = std::ffi::OsString::from_wide(&[half]);
        let path = dir.path().join("roms").join(name).with_extension("gba");
        fs::write(path, []).unwrap();
    }
    let lib = collect(dir.path(), None, vec![exe], vec![]);
    assert_eq!(lib.games.len(), 3);
    // Saved choices are stored under these keys, so valid names must keep theirs.
    let path = Path::new("C:/Roms/É 星 \u{fffd} 🎮.GBA");
    assert_eq!(key(path), "c:\\roms\\é 星 \u{fffd} 🎮.gba");
}

#[test]
fn scan_notes_say_what_happened_first_and_keep_windows_words_below() {
    let path = Path::new(r"C:\Program Files\WindowsApps");
    let denied = io::Error::from_raw_os_error(5);
    let note = super::note(path, "folder", denied.kind(), &denied);
    let (what, detail) = note.split_once('\n').unwrap();
    assert_eq!(what, "Addedami couldn't access the folder WindowsApps.");
    assert!(detail.starts_with(r"C:\Program Files\WindowsApps — "));
    assert!(detail.ends_with("(os error 5)"), "{detail}");

    let gone = io::Error::from_raw_os_error(3);
    let note = super::note(
        Path::new(r"D:\Games\ACE 2.0 patcher"),
        "folder",
        gone.kind(),
        gone,
    );
    assert!(note.starts_with("The folder ACE 2.0 patcher could no longer be found.\n"));

    // A scan of a folder that has gone says so in the same words.
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("Moved away");
    let err = super::walk(&missing, 1, |_| {}).unwrap_err().to_string();
    assert!(
        err.starts_with("The folder Moved away could no longer be found.\n"),
        "{err}"
    );
    assert!(err.contains(&missing.display().to_string()));
}
