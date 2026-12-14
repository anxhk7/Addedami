use super::*;
use crate::store::Change;

fn setup(dir: &TempDir, programs: &[&str]) -> Store {
    let mut db = Store::open(&dir.path().join("matches.db")).unwrap();
    for name in programs {
        let exe = file(dir.path(), &format!("tools/{name}.exe"), []);
        file(dir.path(), "tools/portable.txt", []);
        db.change(Change::Emulator(
            catalog::identify(&exe).unwrap().id.into(),
            Some(exe),
        ))
        .unwrap();
    }
    let folder = dir.path().join("mixed");
    fs::create_dir_all(&folder).unwrap();
    db.change(Change::AddFolder(MIXED.into(), folder)).unwrap();
    db
}

fn scan(dir: &TempDir, db: &mut Store) -> Library {
    collect(dir.path(), Some(db), vec![], vec![])
}

fn ps_image(boot: &str, raw: bool) -> Vec<u8> {
    let size = if raw { 2352 } else { 2048 };
    let at = |i: usize| i * size + if raw { 24 } else { 0 };
    let mut data = vec![0; size * 20];
    if raw {
        data[1..11].fill(255);
        data[15] = 2;
    }
    let volume = &mut data[at(16)..];
    volume[1..6].copy_from_slice(b"CD001");
    volume[8..19].copy_from_slice(b"PLAYSTATION");
    volume[158] = 17;
    volume[167] = 8;
    let record = &mut data[at(17)..];
    record[0] = 46;
    record[2] = 18;
    record[32] = 12;
    record[33..45].copy_from_slice(b"SYSTEM.CNF;1");
    let line = format!(r"{boot} = cdrom0:\SLUS_123.45;1");
    data[at(18)..at(18) + line.len()].copy_from_slice(line.as_bytes());
    data
}

#[test]
fn mixed_discs_choose_launch_profile_and_recheck_cue_tracks() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut db = setup(
        &dir,
        &[
            "Dolphin",
            "pcsx2",
            "duckstation-qt",
            "PPSSPPWindows",
            "Kronos",
            "flycast",
        ],
    );
    let disc = file(root, "mixed/A.ISO", ps_image("BOOT2", false));
    let track = file(root, "mixed/B.bin", ps_image("BOOT", true));
    file(root, "mixed/B.cue", "FILE B.bin BINARY");
    file(root, "mixed/C.iso", b"SEGA SEGASATURN ");
    let mut pbp = [0; 48];
    pbp[..4].copy_from_slice(b"\0PBP");
    pbp[36] = 40;
    pbp[40..].copy_from_slice(b"PSISOIMG");
    file(root, "mixed/D.pbp", pbp);
    pbp[40..].copy_from_slice(b"~PSPdata");
    file(root, "mixed/E.pbp", pbp);
    file(root, "mixed/F.cue", "FILE F.bin BINARY");
    file(root, "mixed/F.bin", b"SEGA SEGAKATANA ");
    let mut umd = vec![0; 17 * 2048];
    let vol = &mut umd[16 * 2048..];
    vol[1..6].copy_from_slice(b"CD001");
    vol[8..16].copy_from_slice(b"PSP GAME");
    file(root, "mixed/G.iso", umd);
    let lib = scan(&dir, &mut db);
    assert_eq!(
        lib.games.iter().map(|g| g.system).collect::<Vec<_>>(),
        ["ps2", "ps1", "saturn", "ps1", "psp", "dreamcast", "psp"]
    );
    assert_eq!(lib.games[0].disc_code.as_deref(), Some("SLUS-12345"));
    let command = lib.command(0).unwrap();
    assert!(Path::new(command.get_program()).ends_with("pcsx2.exe"));
    assert_eq!(Path::new(command.get_args().last().unwrap()), disc);
    fs::write(track, ps_image("BOOT2", true)).unwrap();
    let lib = scan(&dir, &mut db);
    assert_eq!(lib.games[1].system, "ps2");
    assert_eq!(lib.reused_headers, 5);
}

#[test]
fn xbox_directory_links_are_bounded_and_case_insensitive() {
    let dir = tempdir().unwrap();
    let mut db = setup(&dir, &["xemu", "xenia"]);
    let mut data = vec![0; 34 * 2048];
    let desc = &mut data[32 * 2048..];
    desc[..20].copy_from_slice(b"MICROSOFT*XBOX*MEDIA");
    desc[20] = 33;
    desc[24] = 64;
    desc[2048] = 8;
    desc[2080] = 8; // cycle
    desc[2093] = 11;
    file(dir.path(), "mixed/Bad.iso", &data);
    data[33 * 2048 + 46..33 * 2048 + 57].copy_from_slice(b"DEFAULT.XEX");
    file(dir.path(), "mixed/A.iso", &data);
    data[33 * 2048 + 46..33 * 2048 + 57].copy_from_slice(b"default.xbe");
    file(dir.path(), "mixed/B.iso", &data);
    let lib = scan(&dir, &mut db);
    assert_eq!(lib.pending.len(), 1);
    assert_eq!(lib.games[0].system, "xbox360");
    assert_eq!(lib.games[1].system, "xbox");
}

fn choose(db: &mut Store, path: &Path, emulator: &str, system: &str) {
    db.change(Change::Match(
        path.into(),
        Some(GameMatch {
            emulator: emulator.into(),
            system: system.into(),
        }),
    ))
    .unwrap();
}

#[test]
fn manual_matches_survive_restart_and_move_then_reset_independently() {
    let dir = tempdir().unwrap();
    let mut db = setup(&dir, &["pcsx2", "duckstation-qt"]);
    let game = file(dir.path(), "mixed/sub/Game.chd", []);
    let lib = scan(&dir, &mut db);
    assert_eq!(lib.pending.len(), 1);
    assert!(lib.command(0).is_err());
    db.save_edit(
        &game,
        &Edits {
            favorite: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    choose(&mut db, &game, "duckstation", "ps1");
    drop(db);
    let mut db = Store::open(&dir.path().join("matches.db")).unwrap();
    let lib = scan(&dir, &mut db);
    assert!(lib.games[0].manual && lib.games[0].favorite);
    assert_eq!(lib.games[0].system, "ps1");
    let folder = lib.sources.folders[0].clone();
    let to = dir.path().join("new");
    fs::rename(&folder.path, &to).unwrap();
    db.change(Change::Locate(folder, to.clone())).unwrap();
    let game = to.join("sub/Game.chd");
    assert_eq!(scan(&dir, &mut db).games[0].system, "ps1");
    db.change(Change::Emulator("duckstation".into(), None))
        .unwrap();
    let lib = scan(&dir, &mut db);
    assert!(lib.games.is_empty() && lib.pending[0].manual);
    choose(&mut db, &game, "pcsx2", "ps1");
    assert!(scan(&dir, &mut db).games.is_empty());
    choose(&mut db, &game, "pcsx2", "ps2");
    let lib = scan(&dir, &mut db);
    assert_eq!(lib.games[0].system, "ps2");
    assert!(lib.games[0].favorite);
    db.change(Change::Match(game.clone(), None)).unwrap();
    assert!(!scan(&dir, &mut db).pending[0].manual);
    assert_eq!(db.edits().unwrap()[&key(&game)].favorite, Some(true));
}

#[test]
fn v2_upgrade_keeps_artwork_settings_and_rolls_back_conflicting_matches() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("matches.db");
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(
        "CREATE TABLE folders (emulator TEXT NOT NULL, id TEXT NOT NULL,
        path TEXT NOT NULL, PRIMARY KEY(emulator,id));
        CREATE TABLE emulators (id TEXT PRIMARY KEY, path TEXT NOT NULL);
         CREATE TABLE legacy (id INTEGER PRIMARY KEY CHECK(id=1), profile BLOB NOT NULL);
         CREATE TABLE discs (id TEXT PRIMARY KEY, size INTEGER NOT NULL, created INTEGER NOT NULL,
             modified INTEGER NOT NULL, system TEXT NOT NULL, code TEXT NOT NULL);
        CREATE TABLE edits (id TEXT PRIMARY KEY, title TEXT, favorite INTEGER, hidden INTEGER);
        CREATE TABLE covers (id TEXT PRIMARY KEY, png BLOB NOT NULL);
        CREATE TABLE artwork_settings (id INTEGER PRIMARY KEY, downloads INTEGER NOT NULL);
        INSERT INTO artwork_settings VALUES (1,0);
        PRAGMA user_version=2;",
    )
    .unwrap();
    drop(old);
    let mut db = Store::open(&path).unwrap();
    assert!(!db.artwork().unwrap().1);
    let source = dir.path().join("old");
    let dest = dir.path().join("new");
    db.change(Change::AddFolder(MIXED.into(), source.clone()))
        .unwrap();
    choose(&mut db, &source.join("Game.chd"), "pcsx2", "ps2");
    choose(&mut db, &dest.join("Game.chd"), "duckstation", "ps1");
    let folder = db.sources().unwrap().folders.remove(0);
    assert!(db.change(Change::Locate(folder, dest)).is_err());
    assert_eq!(db.sources().unwrap().folders[0].path, source);
    assert_eq!(db.matches().unwrap().len(), 2);
}

#[test]
fn identified_disc_with_missing_emulator_cannot_launch_through_another_profile() {
    let dir = tempdir().unwrap();
    let mut db = setup(&dir, &["duckstation-qt"]);
    file(dir.path(), "mixed/Example.iso", ps_image("BOOT2", false));
    let lib = scan(&dir, &mut db);
    assert!(lib.games.is_empty());
    assert!(lib.pending[0].reason.contains("PlayStation 2"));
    let exe = file(dir.path(), "tools/pcsx2.exe", []);
    db.change(Change::Emulator("pcsx2".into(), Some(exe)))
        .unwrap();
    let lib = scan(&dir, &mut db);
    assert_eq!(lib.games[0].system, "ps2");
    assert_eq!(lib.reused_headers, 1);
    assert!(lib.pending.is_empty());
}

#[test]
fn shared_folder_does_not_let_first_emulator_claim_ambiguous_files() {
    let dir = tempdir().unwrap();
    let mut db = setup(&dir, &["pcsx2", "duckstation-qt", "snes9x", "bsnes"]);
    let root = dir.path().join("shared");
    for id in ["duckstation", "pcsx2", "snes9x"] {
        db.change(Change::AddFolder(id.into(), root.clone()))
            .unwrap();
    }
    file(&root, "Unknown.iso", []);
    file(&root, "Test.iso", ps_image("BOOT2", false));
    let game = file(&root, "Puzzle.sfc", []);
    choose(&mut db, &game, "bsnes", "snes");
    let lib = scan(&dir, &mut db);
    assert_eq!(lib.pending.len(), 1);
    assert_eq!(lib.games.len(), 2);
    assert_eq!(
        lib.installs[lib.games[0].install().unwrap()].emu.id,
        "bsnes"
    );
    assert_eq!(lib.games[1].system, "ps2");
}
