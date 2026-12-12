use super::*;
use crate::store::{Change, GameMatch, Location, Update};

#[test]
fn portable_roots_read_only_configured_game_directories() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let snes = "PortableApps/Snes9xPortable/App/Snes9x";
    file(root, &format!("{snes}/snes9x-x64.exe"), []);
    file(
        root,
        &format!("{snes}/snes9x.conf"),
        "\u{feff}[Settings\\Win\\Files]\nDir:Roms = \".\\My ##1 games\"  # ROM directory\nDir:SRAM=Saves\n[Other]\nDir:Roms=Saves",
    );
    file(root, &format!("{snes}/My #1 games/Nested/First.sfc"), []);
    file(root, &format!("{snes}/Saves/Omitted.sfc"), []);
    file(root, "Emulation/Emulators/PSP/PPSSPPWindows64.exe", []);
    let games = root.join("PSP library");
    file(root, "PSP library/Second.cso", []);
    file(root, "Other/Omitted.cso", []);
    file(
        root,
        "Emulation/Emulators/PSP/memstick/PSP/SYSTEM/ppsspp.ini",
        format!(
            "[PinnedPaths]\nPath0={}\nPath1=https://example.invalid\nPath2=..\\Other\n[Recent]\nPath3={}",
            games.display(),
            root.join("Other").display()
        ),
    );
    file(root, "Downloads/mGBA.exe", []);
    let lib = collect(root, None, vec![], config::portable_roots(root).collect());
    assert!(lib.issues.is_empty(), "{:?}", lib.issues);
    assert_eq!(lib.installs.len(), 2);
    assert!(lib.installs.iter().all(|i| i.automatic));
    assert_eq!(
        lib.games
            .iter()
            .map(|g| (g.name.as_str(), g.system))
            .collect::<Vec<_>>(),
        [("First", "snes"), ("Second", "psp")]
    );
}

fn scan(location: &Location, change: Change) -> Box<Library> {
    let Update::Scanned(lib) = location.run(change, None).unwrap() else {
        panic!()
    };
    lib
}

#[test]
fn obsolete_saved_files_warn_without_hiding_other_sources_or_blocking_imports() {
    let dir = Arc::new(tempdir().unwrap());
    let location = Location::Temporary(dir.clone());
    let root = dir.path();
    let exe = file(root, "tools/mGBA.exe", []);
    let folder = root.join("Collection");
    file(root, "Collection/First.gba", []);
    let game = file(root, "Loose/Second.gb", []);
    scan(
        &location,
        Change::Emulator("mgba".into(), Some(exe.clone())),
    );
    scan(
        &location,
        Change::AddPaths(vec![folder.clone(), game.clone()]),
    );
    let db = rusqlite::Connection::open(location.root().unwrap().join("library.sqlite3")).unwrap();
    db.execute(
        "INSERT INTO game_files VALUES ('obsolete', ?)",
        [root.join("Old.removed").to_str().unwrap()],
    )
    .unwrap();
    db.execute("INSERT INTO game_files VALUES ('broken', x'ff')", [])
        .unwrap();
    let lib = scan(&location, Change::Refresh);
    assert!(lib.import_ready && !lib.recovery_needed);
    assert_eq!(lib.sources.executables["mgba"], exe);
    assert_eq!(lib.sources.folders[0].path, folder);
    assert_eq!(lib.sources.files, [game]);
    assert_eq!(lib.games.len(), 2);
    assert_eq!(lib.issues.len(), 2);
    assert!(lib.issues.iter().any(|issue| issue.contains("Old.removed")));
    let another = file(root, "Loose/Third.gbc", []);
    let lib = scan(&location, Change::AddPaths(vec![another]));
    assert_eq!(lib.games.len(), 3);
    assert!(!lib.recovery_needed);
}

#[test]
fn individual_files_survive_rescans_offline_drives_and_manual_matching() {
    let dir = Arc::new(tempdir().unwrap());
    let location = Location::Temporary(dir.clone());
    let root = dir.path();
    let game = file(root, "Solo/Étoile.chd", []);
    file(root, "Solo/Sibling.chd", []);
    let invalid = file(root, "Solo/Fake.exe", []);
    let bios = file(root, "Solo/BIOS.bin", vec![0; 524288]);
    let lib = scan(
        &location,
        Change::AddPaths(vec![
            game.clone(),
            game.clone(),
            invalid.clone(),
            bios,
            root.join("Missing.gba"),
        ]),
    );
    assert_eq!(lib.sources.files, std::slice::from_ref(&game));
    assert!(lib.sources.folders.is_empty());
    assert_eq!(lib.pending.len(), 1);
    assert!(lib.add_report.unwrap().contains("Skipped 3"));
    assert!(location.run(Change::AddPaths(vec![invalid]), None).is_err());
    let exe = file(root, "tools/duckstation-qt.exe", []);
    file(root, "tools/portable.txt", []);
    let lib = scan(&location, Change::Emulator("duckstation".into(), Some(exe)));
    assert_eq!(lib.pending.len(), 1);
    assert!(lib.games.is_empty());
    let lib = scan(
        &location,
        Change::Match(
            game.clone(),
            Some(GameMatch {
                emulator: "duckstation".into(),
                system: "ps1".into(),
            }),
        ),
    );
    assert_eq!(lib.games.len(), 1);
    assert!(lib.games[0].manual);
    let offline = root.join("offline");
    fs::rename(&game, &offline).unwrap();
    let lib = scan(&location, Change::Refresh);
    assert!(lib.games.is_empty() && !lib.issues.is_empty());
    fs::rename(&offline, &game).unwrap();
    let lib = scan(&location, Change::Refresh);
    assert_eq!(lib.games[0].path, game);
    let lib = scan(&location, Change::RemoveFile(game.clone()));
    assert!(lib.games.is_empty() && lib.sources.files.is_empty() && game.is_file());
}

#[test]
fn adding_one_excluded_game_leaves_the_original_profile_untouched() {
    let dir = Arc::new(tempdir().unwrap());
    let location = Location::Temporary(dir.clone());
    let root = dir.path();
    let exe = file(root, "tools/mGBA.exe", []);
    let game = file(root, "games/Puzzle.gba", []);
    file(root, "games/Other.gba", []);
    let folders = json!([{
        "emulator": "mgba", "path": root.join("games"), "recursive": true,
        "removed": ["Puzzle.gba", "Other.gba"]
    }])
    .to_string();
    let profile = file(root, "Addedami/gamefolders.json", &folders);
    let lib = scan(&location, Change::Emulator("mgba".into(), Some(exe)));
    assert!(lib.games.is_empty());
    let lib = scan(&location, Change::AddPaths(vec![game.clone()]));
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].path, game);
    let lib = scan(&location, Change::RemoveFile(game));
    assert!(lib.games.is_empty());
    assert_eq!(fs::read_to_string(profile).unwrap(), folders);
}

#[test]
fn mixed_drop_deduplicates_tracks_and_follows_folder_relocation() {
    let dir = Arc::new(tempdir().unwrap());
    let location = Location::Temporary(dir.clone());
    let root = dir.path();
    let exe = file(root, "tools/duckstation-qt.exe", []);
    file(root, "tools/portable.txt", []);
    scan(&location, Change::Emulator("duckstation".into(), Some(exe)));
    // Lowercasing the dotted I expands the lookup key by one code point.
    let track = file(root, "İstanbul/Game.bin", []);
    let sheet = file(root, "İstanbul/Game.cue", "FILE Game.bin BINARY");
    let lib = scan(
        &location,
        Change::AddPaths(vec![track.clone(), sheet.clone()]),
    );
    assert_eq!(lib.pending.len(), 1);
    assert_eq!(lib.pending[0].path, sheet);
    assert!(lib.games.is_empty());
    let old = root.join("İstanbul");
    let lib = scan(&location, Change::AddPaths(vec![old.clone(), track]));
    assert_eq!(lib.sources.folders[0].emulator, MIXED);
    assert_eq!(lib.pending.len(), 1);
    assert!(lib.games.is_empty());
    let new = root.join("New Folder");
    fs::rename(old, &new).unwrap();
    let lib = scan(
        &location,
        Change::Locate(lib.sources.folders[0].clone(), new.clone()),
    );
    assert_eq!(
        lib.sources.files,
        [new.join("Game.bin"), new.join("Game.cue")]
    );
    assert_eq!(lib.pending.len(), 1);
    assert!(lib.games.is_empty());
}
