use super::*;
use crate::store::Change;

fn reopen(dir: &TempDir) -> Store {
    Store::open(&dir.path().join("native.sqlite3")).unwrap()
}

fn restart(dir: &TempDir) -> Library {
    collect(dir.path(), Some(&mut reopen(dir)), vec![], vec![])
}

#[test]
fn saves_choices_and_game_edits_across_restarts() {
    let dir = tempdir().unwrap();
    let exe = file(dir.path(), "tools/mGBA.exe", []);
    let game = file(dir.path(), "handheld/Puzzle.gba", []);
    let root = game.parent().unwrap().to_owned();
    let mut db = reopen(&dir);
    db.change(Change::Emulator("mgba".into(), Some(exe.clone())))
        .unwrap();
    db.change(Change::AddFolder("mgba".into(), root.clone()))
        .unwrap();
    db.change(Change::AddFolder("mgba".into(), root)).unwrap();
    db.save_edit(
        &game,
        &Edits {
            title: Some("My Puzzle".into()),
            favorite: Some(true),
            hidden: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    drop(db);
    let lib = restart(&dir);
    assert_eq!(lib.installs[0].path, exe);
    assert_eq!(lib.sources.folders.len(), 1);
    assert_eq!(lib.games.len(), 1);
    let item = &lib.games[0];
    assert!(item.hidden && item.favorite);
    assert_eq!(item.search, "my puzzle");
    reopen(&dir).save_edit(&game, &Edits::default()).unwrap();
    let lib = restart(&dir);
    assert_eq!(lib.games[0].name, "Puzzle");
    assert!(!lib.games[0].favorite && !lib.games[0].hidden);
    reopen(&dir)
        .change(Change::RemoveFolder(lib.sources.folders[0].clone()))
        .unwrap();
    assert!(restart(&dir).games.is_empty());
    assert!(game.is_file());
    reopen(&dir)
        .change(Change::Emulator("mgba".into(), None))
        .unwrap();
    assert!(restart(&dir).installs.is_empty());
}

#[test]
fn missing_folder_retains_edits_and_reconnects_by_relative_path() {
    let dir = tempdir().unwrap();
    let exe = file(dir.path(), "mGBA.exe", []);
    let game = file(dir.path(), "old/Nested/Puzzle.gba", []);
    let old = dir.path().join("old");
    let new = dir.path().join("moved");
    let mut db = reopen(&dir);
    db.change(Change::Emulator("mgba".into(), Some(exe)))
        .unwrap();
    db.change(Change::AddFolder("mgba".into(), old.clone()))
        .unwrap();
    let settings = options::LaunchSettings {
        fullscreen: Some(true),
        arguments: "--scale\n2".into(),
        ..Default::default()
    };
    db.save_launch(&game, "mgba", &settings).unwrap();
    db.save_edit(
        &game,
        &Edits {
            favorite: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    fs::rename(&old, &new).unwrap();
    let missing = restart(&dir);
    assert!(missing.games.is_empty());
    assert!(missing.issues.iter().any(|s| s.contains("old")));
    db.change(Change::Locate(missing.sources.folders[0].clone(), new))
        .unwrap();
    let lib = restart(&dir);
    assert!(lib.games[0].favorite);
    assert_eq!(lib.games[0].launch, settings);
    assert_eq!(lib.plan(0).unwrap().flags, ["-f", "--scale", "2"]);
}

#[test]
fn conflict_rolls_back_both_folder_and_edits() {
    let dir = tempdir().unwrap();
    let old = dir.path().join("old");
    let other = dir.path().join("other");
    let mut db = reopen(&dir);
    db.change(Change::AddFolder("mgba".into(), old.clone()))
        .unwrap();
    for root in [&old, &other] {
        db.save_edit(
            &root.join("test.gba"),
            &Edits {
                title: Some(root.display().to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let folder = db.sources().unwrap().folders.remove(0);
    assert!(db.change(Change::Locate(folder, other.clone())).is_err());
    let db = reopen(&dir);
    assert_eq!(db.sources().unwrap().folders[0].path, old);
    let edits = db.edits().unwrap();
    for root in [&old, &other] {
        assert_eq!(
            edits[&key(&root.join("test.gba"))].title,
            Some(root.display().to_string())
        );
    }
}

#[test]
fn snapshot_is_exactly_the_reviewed_emulator_data_and_can_be_undone() {
    let dir = tempdir().unwrap();
    let exe = file(dir.path(), "mGBA.exe", []);
    let target = file(dir.path(), "Elsewhere/Test.gba", []);
    file(
        dir.path(),
        "emulators.json",
        json!({"mgba":exe,"program":"other.exe"}).to_string(),
    );
    let original = file(
        dir.path(),
        "library.json",
        json!([
            {"emulator":"mgba","target":target,"name":"Before","favorite":true,"args":"ignored"},
            {"target":exe,"name":"Desktop app"}
        ])
        .to_string(),
    );
    let preview = restart(&dir);
    assert!(preview.import_ready && !preview.imported);
    assert_eq!(preview.legacy.entries.len(), 1);
    assert_eq!(preview.legacy.executables.len(), 1);
    assert_eq!(preview.legacy.skipped, 2);
    let live = json!([{"emulator":"mgba","target":target,"name":"After"}]).to_string();
    fs::write(&original, &live).unwrap();
    let mut db = reopen(&dir);
    db.change(Change::Import(preview.legacy)).unwrap();
    let lib = restart(&dir);
    assert!(lib.imported);
    assert_eq!(lib.games[0].name, "Before");
    assert!(lib.games[0].favorite);
    assert_eq!(lib.command(0).unwrap().get_args().count(), 1);
    db.save_edit(
        &target,
        &Edits {
            hidden: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    db.change(Change::UseLive).unwrap();
    let lib = restart(&dir);
    assert!(!lib.imported);
    assert_eq!(lib.games[0].name, "After");
    assert!(lib.games[0].hidden && !lib.games[0].favorite);
    assert_eq!(fs::read_to_string(&original).unwrap(), live);
    fs::write(original, b"broken").unwrap();
    assert!(!restart(&dir).import_ready);
}

#[test]
fn import_exclusions_stay_inside_the_reviewed_folder() {
    let dir = tempdir().unwrap();
    let profile = dir.path();
    let outside = file(profile, "other/Game.gba", []);
    let original = json!([{
        "emulator":"mgba", "path":profile.join("games"), "recursive":true,
        "removed":["nested/game.gba","../other/Game.gba",outside]
    }])
    .to_string();
    let path = file(profile, "gamefolders.json", &original);
    let lib = restart(&dir);
    assert_eq!(lib.legacy.skipped, 2);
    assert_eq!(
        lib.legacy.folders[0].removed,
        vec![PathBuf::from("nested/game.gba")]
    );
    reopen(&dir).change(Change::Import(lib.legacy)).unwrap();
    assert_eq!(restart(&dir).legacy.folders[0].removed.len(), 1);
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[test]
fn only_unchanged_discs_reuse_header_and_cover_id() {
    let dir = tempdir().unwrap();
    let exe = file(dir.path(), "Dolphin.exe", []);
    file(dir.path(), "portable.txt", []);
    let mut bytes = [0u8; 32];
    bytes[..6].copy_from_slice(b"TEST01");
    bytes[28..].copy_from_slice(&0xc2339f3du32.to_be_bytes());
    let path = file(dir.path(), "roms/Alpha.iso", bytes);
    file(dir.path(), "roms/Beta.iso", bytes);
    reopen(&dir)
        .change(Change::Emulator("dolphin".into(), Some(exe)))
        .unwrap();
    let first = restart(&dir);
    assert_eq!(first.reused_headers, 0);
    assert_eq!(first.games[0].system, "gamecube");
    assert_eq!(restart(&dir).reused_headers, 2);
    bytes[..6].copy_from_slice(b"NEXT01");
    bytes[24..28].copy_from_slice(&0x5d1c9ea3u32.to_be_bytes());
    fs::write(&path, bytes).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(std::time::SystemTime::now() + Duration::from_secs(5))
        .unwrap();
    drop(file);
    let lib = restart(&dir);
    assert_eq!(lib.reused_headers, 1);
    assert_eq!(lib.games[0].system, "wii");
    assert_eq!(lib.games[0].disc_code.as_deref(), Some("NEXT01"));
    assert_eq!(restart(&dir).reused_headers, 2);
}

#[test]
fn unreadable_header_cache_keeps_saved_profile_and_edits() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("native.sqlite3");
    let exe = file(dir.path(), "mGBA.exe", []);
    let game = file(dir.path(), "roms/Puzzle.gba", []);
    let mut db = reopen(&dir);
    db.change(Change::Import(Arc::new(Legacy::default())))
        .unwrap();
    db.change(Change::Emulator("mgba".into(), Some(exe)))
        .unwrap();
    db.save_edit(
        &game,
        &Edits {
            hidden: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    rusqlite::Connection::open(path)
        .unwrap()
        .execute_batch("INSERT INTO discs VALUES ('bad', -1, 0, 0, 'wii', 'TEST01')")
        .unwrap();
    let lib = restart(&dir);
    assert!(lib.imported && lib.import_ready);
    assert!(lib.games[0].hidden);
    assert!(!lib.issues.is_empty());
}

#[test]
fn upgrades_v1_keeps_edits_and_saves_cover_independently() {
    let dir = tempdir().unwrap();
    let game = file(dir.path(), "games/Title.gba", []);
    let image = file(
        dir.path(),
        "custom.png",
        include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png"),
    );
    let path = dir.path().join("native.sqlite3");
    let previous = rusqlite::Connection::open(&path).unwrap();
    previous.execute_batch("CREATE TABLE edits (id TEXT PRIMARY KEY, title TEXT, favorite INTEGER, hidden INTEGER);
        CREATE TABLE emulators (id TEXT PRIMARY KEY, path TEXT NOT NULL);
        CREATE TABLE folders (emulator TEXT NOT NULL, id TEXT NOT NULL, path TEXT NOT NULL, PRIMARY KEY(emulator,id));
        CREATE TABLE legacy (id INTEGER PRIMARY KEY CHECK(id=1), profile BLOB NOT NULL);
        CREATE TABLE discs (id TEXT PRIMARY KEY, size INTEGER NOT NULL, created INTEGER NOT NULL,
            modified INTEGER NOT NULL, system TEXT NOT NULL, code TEXT NOT NULL);
        PRAGMA user_version=1;").unwrap();
    previous
        .execute("INSERT INTO edits VALUES (?, 'Saved', 1, 0)", [key(&game)])
        .unwrap();
    drop(previous);
    let mut db = reopen(&dir);
    assert!(db.artwork().unwrap().1);
    db.change(Change::Downloads(false)).unwrap();
    db.set_cover(&game, Some(&image)).unwrap();
    fs::remove_file(image).unwrap();
    drop(db);
    let mut db = reopen(&dir);
    assert!(!db.artwork().unwrap().1);
    assert_eq!(db.edits().unwrap()[&key(&game)].favorite, Some(true));
    let png = db.cover(&game).unwrap();
    assert_eq!(crate::art::decode(&png).unwrap().width(), 540);
    let bad = file(dir.path(), "bad.png", b"invalid");
    assert!(db.set_cover(&game, Some(&bad)).is_err());
    assert_eq!(db.cover(&game), Some(png.clone()));
    db.change(Change::AddFolder(
        "mgba".into(),
        game.parent().unwrap().into(),
    ))
    .unwrap();
    let old = db.sources().unwrap().folders.remove(0);
    let new = dir.path().join("moved");
    db.change(Change::Locate(old, new.clone())).unwrap();
    let moved = new.join("Title.gba");
    assert_eq!(db.cover(&moved), Some(png));
    assert!(db.cover(&game).is_none());
    db.set_cover(&moved, None).unwrap();
    assert!(db.cover(&moved).is_none());
    assert_eq!(
        db.edits().unwrap()[&key(&moved)].title.as_deref(),
        Some("Saved")
    );
}

#[test]
fn large_high_detail_custom_covers_round_trip_and_existing_oversized_blobs_stay_readable() {
    let dir = tempdir().unwrap();
    let game = file(dir.path(), "games/Detailed.gba", []);
    // Deterministic high-entropy 1080x1440 RGBA image whose 540x720 PNG exceeds 1 MiB.
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 24) as u8
    };
    let noisy = image::RgbaImage::from_fn(1080, 1440, |x, y| {
        // One translucent corner pixel forces RGBA PNG output (>1.4 MiB at 540x720).
        let a = if x == 0 && y == 0 { 254 } else { 255 };
        image::Rgba([next(), next(), next(), a])
    });
    let mut raw = Vec::new();
    noisy
        .write_to(&mut std::io::Cursor::new(&mut raw), image::ImageFormat::Png)
        .unwrap();
    let image = file(dir.path(), "noisy.png", &raw);
    let db = reopen(&dir);
    db.set_cover(&game, Some(&image)).unwrap();
    let saved = db
        .cover(&game)
        .expect("saved custom cover must be readable");
    assert!(saved.len() > 1_048_576);
    assert_eq!(crate::art::decode(&saved).unwrap().size, [540, 720]);

    // Existing >1 MiB valid custom cover written by an earlier build must also read back.
    let legacy_game = file(dir.path(), "games/Existing.gba", []);
    let conn = rusqlite::Connection::open(dir.path().join("native.sqlite3")).unwrap();
    conn.execute(
        "INSERT OR REPLACE INTO covers VALUES (?, ?)",
        rusqlite::params![key(&legacy_game), &saved],
    )
    .unwrap();
    drop(conn);
    assert_eq!(db.cover(&legacy_game).as_deref(), Some(saved.as_slice()));
}

#[test]
fn refuses_unknown_schema_without_replacing_it() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("library.sqlite3");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA user_version=999").unwrap();
    assert!(Store::open(&path).is_err());
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        999
    );
}

#[test]
fn cover_image_saves_png_bytes_and_enforces_limit() {
    let dir = Arc::new(tempdir().unwrap());
    let location = crate::store::Location::Temporary(dir.clone());
    let game = file(dir.path(), "games/Choice.gba", []);
    let sample = include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png");
    let png = crate::art::normalized(sample, false).unwrap();
    let update = location
        .run(Change::CoverImage(3, game.clone(), png.clone()), None)
        .unwrap();
    assert!(matches!(update, crate::store::Update::Cover(3)));
    let db = Store::reader(&location.root().unwrap().join("library.sqlite3")).unwrap();
    assert_eq!(db.cover(&game), Some(png));

    let oversized = vec![0u8; 4 * 1024 * 1024 + 1];
    assert!(
        location
            .run(Change::CoverImage(3, game, oversized), None)
            .is_err()
    );
}

#[test]
fn locating_a_moved_game_file_keeps_edits_cover_match_launch_settings_and_order() {
    let dir = Arc::new(tempdir().unwrap());
    let location = crate::store::Location::Temporary(dir.clone());
    let root = dir.path();
    let exe = file(root, "tools/mGBA.exe", []);
    let old = file(root, "old/Adventure.gba", []);
    let other = file(root, "other/Existing.gba", []);
    let sample = include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png");
    let png = crate::art::normalized(sample, false).unwrap();

    location
        .run(Change::Emulator("mgba".into(), Some(exe)), None)
        .unwrap();
    location
        .run(Change::AddPaths(vec![old.clone(), other.clone()]), None)
        .unwrap();
    let edits = Edits {
        title: Some("Renamed Adventure".into()),
        favorite: Some(true),
        ..Default::default()
    };
    let settings = options::LaunchSettings {
        fullscreen: Some(true),
        arguments: "--scale\n2".into(),
        ..Default::default()
    };
    location
        .run(Change::Edit(0, old.clone(), edits), None)
        .unwrap();
    location
        .run(Change::CoverImage(0, old.clone(), png.clone()), None)
        .unwrap();
    location
        .run(
            Change::Match(
                old.clone(),
                Some(GameMatch {
                    emulator: "mgba".into(),
                    system: "gba".into(),
                }),
            ),
            None,
        )
        .unwrap();
    location
        .run(
            Change::Launch(0, old.clone(), "mgba".into(), settings.clone()),
            None,
        )
        .unwrap();
    location
        .run(
            Change::Arrange("All games".into(), vec![key(&old), key(&other)]),
            None,
        )
        .unwrap();

    // Move the file so a scan marks it missing.
    let moved = root.join("moved/Adventure.gba");
    fs::create_dir_all(moved.parent().unwrap()).unwrap();
    fs::rename(&old, &moved).unwrap();
    let crate::store::Update::Scanned(missing) = location.run(Change::Refresh, None).unwrap()
    else {
        panic!("expected scan");
    };
    assert!(missing.missing.contains(&key(&old)));
    assert!(
        missing
            .issues
            .iter()
            .any(|s| s.contains("Locate it in Settings > Library."))
    );

    // Unsupported file and duplicate are refused.
    let txt = file(root, "moved/Notes.txt", []);
    assert!(
        location
            .run(Change::LocateFile(old.clone(), txt), None)
            .is_err()
    );
    let dup = location
        .run(Change::LocateFile(old.clone(), other.clone()), None)
        .err()
        .unwrap();
    assert!(dup.contains("already in your library"), "{dup}");

    // Locating to the moved file restores everything under the new key.
    let crate::store::Update::Scanned(lib) = location
        .run(Change::LocateFile(old.clone(), moved.clone()), None)
        .unwrap()
    else {
        panic!("expected scan");
    };
    assert!(!lib.missing.contains(&key(&old)));
    assert!(!lib.missing.contains(&key(&moved)));
    let game = lib.games.iter().find(|g| g.path == moved).unwrap();
    assert_eq!(game.name, "Renamed Adventure");
    assert!(game.favorite);
    assert!(game.manual);
    assert_eq!(game.launch, settings);
    assert_eq!(lib.view_orders["All games"], [key(&moved), key(&other)]);
    let db = Store::reader(&location.root().unwrap().join("library.sqlite3")).unwrap();
    assert_eq!(db.cover(&moved), Some(png));
    assert!(db.cover(&old).is_none());
}

#[test]
fn locating_a_moved_program_keeps_data_and_updates_start_in() {
    let dir = Arc::new(tempdir().unwrap());
    let location = crate::store::Location::Temporary(dir.clone());
    let root = dir.path();
    let old_exe = file(root, "old/Tool.exe", []);
    let work_dir = root.join("custom-work");
    fs::create_dir(&work_dir).unwrap();
    let link_same_dir = root.join("SameDir.lnk");
    crate::shortcut::program_link(
        &link_same_dir,
        &old_exe,
        "--flag",
        old_exe.parent().unwrap(),
    )
    .unwrap();
    let link_custom_dir = root.join("CustomDir.lnk");
    crate::shortcut::program_link(&link_custom_dir, &old_exe, "--keep", &work_dir).unwrap();
    let stale_dir = root.join("stale-work");
    fs::create_dir(&stale_dir).unwrap();
    let link_stale_dir = root.join("StaleDir.lnk");
    crate::shortcut::program_link(&link_stale_dir, &old_exe, "--stale", &stale_dir).unwrap();

    location
        .run(
            Change::AddPrograms(
                vec![
                    link_same_dir.clone(),
                    link_custom_dir.clone(),
                    link_stale_dir.clone(),
                ],
                true,
            ),
            None,
        )
        .unwrap();
    let sample = include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png");
    let png = crate::art::normalized(sample, false).unwrap();
    location
        .run(
            Change::Edit(
                0,
                link_same_dir.clone(),
                Edits {
                    title: Some("My Tool".into()),
                    favorite: Some(true),
                    ..Default::default()
                },
            ),
            None,
        )
        .unwrap();
    location
        .run(
            Change::CoverImage(0, link_same_dir.clone(), png.clone()),
            None,
        )
        .unwrap();
    location
        .run(
            Change::Arrange("PC".into(), vec![key(&link_same_dir)]),
            None,
        )
        .unwrap();

    let moved_a = file(root, "new-a/Tool.exe", []);
    let moved_b = file(root, "new-b/Tool.exe", []);
    let moved_c = file(root, "new-c/Tool.exe", []);
    fs::remove_file(&old_exe).unwrap();
    fs::remove_dir(&stale_dir).unwrap();

    let crate::store::Update::Scanned(missing) = location.run(Change::Refresh, None).unwrap()
    else {
        panic!("expected scan");
    };
    assert!(missing.missing.contains(&key(&link_same_dir)));
    assert!(
        missing
            .issues
            .iter()
            .any(|s| s.contains("Locate it in Settings > Library."))
    );

    // Non-.exe (including .lnk or .gba) is refused for programs.
    let rom = file(root, "new-a/NotExe.gba", []);
    assert!(
        location
            .run(Change::LocateFile(link_same_dir.clone(), rom), None)
            .is_err()
    );
    assert!(
        location
            .run(
                Change::LocateFile(link_same_dir.clone(), link_custom_dir.clone()),
                None,
            )
            .is_err()
    );

    // start_in equal to old target's folder -> cleared to NULL.
    let crate::store::Update::Scanned(lib) = location
        .run(
            Change::LocateFile(link_same_dir.clone(), moved_a.clone()),
            None,
        )
        .unwrap()
    else {
        panic!("expected scan");
    };
    let prog_a = lib.games.iter().find(|g| g.path == moved_a).unwrap();
    assert_eq!(prog_a.name, "My Tool");
    assert!(prog_a.favorite);
    assert_eq!(prog_a.system, "pc");
    let details_a = prog_a.program().unwrap();
    assert_eq!(details_a.target, moved_a);
    assert_eq!(details_a.arguments, "--flag");
    assert_eq!(details_a.start_in, None);
    assert_eq!(lib.view_orders["PC"], [key(&moved_a)]);
    let db = Store::reader(&location.root().unwrap().join("library.sqlite3")).unwrap();
    assert_eq!(db.cover(&moved_a), Some(png));

    // Duplicate against already-located program is refused.
    let dup = location
        .run(
            Change::LocateFile(link_custom_dir.clone(), moved_a.clone()),
            None,
        )
        .err()
        .unwrap();
    assert!(dup.contains("already in your library"), "{dup}");

    // Distinct existing custom start_in is kept.
    let crate::store::Update::Scanned(lib) = location
        .run(
            Change::LocateFile(link_custom_dir.clone(), moved_b.clone()),
            None,
        )
        .unwrap()
    else {
        panic!("expected scan");
    };
    let details_b = lib
        .games
        .iter()
        .find(|g| g.path == moved_b)
        .unwrap()
        .program()
        .unwrap();
    assert_eq!(details_b.arguments, "--keep");
    assert_eq!(details_b.start_in.as_deref(), Some(work_dir.as_path()));

    // Non-existent custom start_in is cleared to NULL.
    let crate::store::Update::Scanned(lib) = location
        .run(
            Change::LocateFile(link_stale_dir.clone(), moved_c.clone()),
            None,
        )
        .unwrap()
    else {
        panic!("expected scan");
    };
    let details_c = lib
        .games
        .iter()
        .find(|g| g.path == moved_c)
        .unwrap()
        .program()
        .unwrap();
    assert_eq!(details_c.arguments, "--stale");
    assert_eq!(details_c.start_in, None);

    // Unknown saved path returns the expected error.
    let missing_err = location
        .run(
            Change::LocateFile(root.join("never/Saved.exe"), moved_c),
            None,
        )
        .err()
        .unwrap();
    assert!(
        missing_err.contains("The saved file changed"),
        "{missing_err}"
    );
}
