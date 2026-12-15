use super::*;
use crate::{
    library::{Legacy, key},
    store::{Change, Edits, GameMatch, Update, run_at, validate_live},
};
use std::sync::Arc;
use tempfile::tempdir;

#[test]
fn restore_recovers_committed_wal_data_and_can_be_undone() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let file = root.join("library.sqlite3");
    let game = root.join("Puzzle.gba");
    let mut db = Store::open(&file).unwrap();
    fs::write(&game, []).unwrap();
    db.add_paths(
        crate::store::checked_paths(std::slice::from_ref(&game), None, Path::metadata).unwrap(),
    )
    .unwrap();
    db.0.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    db.change(Change::Downloads(false)).unwrap();
    let options = crate::library::options::LaunchSettings {
        fullscreen: Some(true),
        ..Default::default()
    };
    db.save_launch(&game, "mgba", &options).unwrap();
    db.change(Change::Match(
        game.clone(),
        Some(GameMatch {
            emulator: "mgba".into(),
            system: "gba".into(),
        }),
    ))
    .unwrap();
    db.save_edit(
        &game,
        &Edits {
            title: Some("First".into()),
            favorite: Some(true),
            hidden: None,
        },
    )
    .unwrap();
    let image = root.join("image.png");
    fs::write(
        &image,
        include_bytes!("../../../../src/assets/branding/Addedami-Pearl.png"),
    )
    .unwrap();
    db.set_cover(&game, Some(&image)).unwrap();
    let cover = db.cover(&game).unwrap();
    let Update::Backups(files) = run_at(root, Change::Backup, None, Some(root)).unwrap() else {
        panic!()
    };
    assert_eq!(files.len(), 1);
    let original = &files[0].name;
    let bytes = fs::read(root.join("backups").join(original)).unwrap();
    db.change(Change::Downloads(true)).unwrap();
    db.change(Change::RemoveFile(game.clone())).unwrap();
    db.save_launch(&game, "mgba", &Default::default()).unwrap();
    db.change(Change::Match(game.clone(), None)).unwrap();
    db.save_edit(&game, &Edits::default()).unwrap();
    db.set_cover(&game, None).unwrap();
    let reader = Store::reader(&file).unwrap();
    restore(&file, original).unwrap();
    assert!(!db.artwork().unwrap().1);
    assert_eq!(db.sources().unwrap().files, std::slice::from_ref(&game));
    assert_eq!(
        db.edits().unwrap()[&key(&game)].title.as_deref(),
        Some("First")
    );
    assert_eq!(db.matches().unwrap()[&key(&game)].emulator, "mgba");
    assert_eq!(
        db.launch_settings(&mut vec![]).unwrap()[&key(&game)]["mgba"],
        options
    );
    assert_eq!(reader.cover(&game).as_ref(), Some(&cover));
    assert_eq!(
        fs::read(root.join("backups").join(original)).unwrap(),
        bytes
    );
    let undo = list(root)
        .unwrap()
        .into_iter()
        .find(|b| b.name.contains("before-restore"))
        .unwrap();
    restore(&file, &undo.name).unwrap();
    assert!(db.artwork().unwrap().1);
    assert!(db.edits().unwrap().is_empty());
    assert!(db.launch_settings(&mut vec![]).unwrap().is_empty());
    assert!(db.sources().unwrap().files.is_empty());
    assert!(reader.cover(&game).is_none());
}

#[test]
fn v4_upgrade_preserves_files_and_skips_bad_launch_settings_individually() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let file = root.join("library.sqlite3");
    let game = root.join("Puzzle.gba");
    fs::write(root.join("mGBA.exe"), []).unwrap();
    fs::write(&game, []).unwrap();
    let mut db = Store::open(&file).unwrap();
    db.add_paths(
        crate::store::checked_paths(std::slice::from_ref(&game), None, Path::metadata).unwrap(),
    )
    .unwrap();
    db.0.execute_batch(
        "DROP TABLE kinds_off; DROP TABLE programs; DROP TABLE view_layouts; DROP TABLE launch_settings; PRAGMA user_version=4;",
    )
    .unwrap();
    drop(db);
    let mut db = Store::open(&file).unwrap();
    let before = list(root).unwrap();
    assert_eq!(before.len(), 1);
    let old = Store::reader(&root.join("backups").join(&before[0].name)).unwrap();
    let saved: String = old
        .0
        .query_row("SELECT path FROM game_files", [], |r| r.get(0))
        .unwrap();
    assert_eq!(Path::new(&saved), game);
    assert_eq!(
        old.0
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        4
    );
    let settings = crate::library::options::LaunchSettings {
        fullscreen: Some(true),
        ..Default::default()
    };
    db.save_launch(&game, "mgba", &settings).unwrap();
    db.0.execute_batch(
        "INSERT INTO launch_settings VALUES ('other','mgba','broken'),
         ('another','mgba','{\"fast_boot\":true}');",
    )
    .unwrap();
    let lib = crate::library::collect(root, Some(&mut db), vec![root.join("mGBA.exe")], vec![]);
    assert_eq!(lib.games[0].launch, settings);
    assert!(!lib.recovery_needed);
    assert_eq!(lib.issues.len(), 2);
}

#[test]
fn upgrade_from_beta_one_keeps_manual_matches_and_backs_up_v3() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let mut db = Store::open(&path).unwrap();
    let game = root.join("Disc.chd");
    db.change(Change::Match(
        game.clone(),
        Some(GameMatch {
            emulator: "duckstation".into(),
            system: "ps1".into(),
        }),
    ))
    .unwrap();
    db.0.execute_batch("DROP TABLE kinds_off; DROP TABLE programs; DROP TABLE view_layouts; DROP TABLE launch_settings; DROP TABLE game_files; PRAGMA user_version=3;")
        .unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    assert_eq!(db.matches().unwrap()[&key(&game)].system, "ps1");
    assert!(db.sources().unwrap().files.is_empty());
    let backups = list(root).unwrap();
    assert_eq!(backups.len(), 1);
    let old = Store::reader(&root.join("backups").join(&backups[0].name)).unwrap();
    assert_eq!(
        old.0
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        3
    );
    assert_eq!(old.matches().unwrap()[&key(&game)].system, "ps1");
}

#[test]
fn pre_upgrade_backup_preserves_old_format_and_restores_using_a_working_copy() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let db = Store::open(&path).unwrap();
    db.0.execute_batch(
        "DROP TABLE kinds_off; DROP TABLE programs; DROP TABLE view_layouts; DROP TABLE launch_settings; DROP TABLE game_files; DROP TABLE game_matches;
         UPDATE artwork_settings SET downloads=0; PRAGMA user_version=2;",
    )
    .unwrap();
    drop(db);
    let mut upgraded = Store::open(&path).unwrap();
    let files = list(root).unwrap();
    assert_eq!(files.len(), 1);
    let name = &files[0].name;
    assert!(name.contains("before-upgrade"));
    let backup = root.join("backups").join(name);
    let before = fs::read(&backup).unwrap();
    let raw = Store::reader(&backup).unwrap();
    assert_eq!(
        raw.0
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    upgraded.change(Change::Downloads(true)).unwrap();
    drop(upgraded);
    restore(&path, name).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), before);
    let restored = Store::open(&path).unwrap();
    assert!(!restored.artwork().unwrap().1);
    assert!(restored.matches().unwrap().is_empty());
}

#[test]
fn invalid_backup_and_future_versions_leave_current_data_alone() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let db = Store::open(&path).unwrap();
    save(&db.0, "manual").unwrap();
    let good = list(root).unwrap().remove(0).name;
    let folder = root.join("backups");
    fs::write(folder.join("broken.sqlite3"), b"broken").unwrap();
    Connection::open(folder.join("newer.sqlite3"))
        .unwrap()
        .execute_batch("PRAGMA user_version=999")
        .unwrap();
    Connection::open(folder.join("other.sqlite3"))
        .unwrap()
        .execute_batch("CREATE TABLE unrelated (id); PRAGMA user_version=3")
        .unwrap();
    let bad = Store::open(&folder.join("bad-profile.sqlite3")).unwrap();
    bad.0
        .execute("INSERT INTO legacy VALUES(1,?)", [b"invalid"])
        .unwrap();
    drop(bad);
    let before = fs::read(&path).unwrap();
    for file in [
        "broken.sqlite3",
        "newer.sqlite3",
        "other.sqlite3",
        "bad-profile.sqlite3",
        r"..\library.sqlite3",
        "missing.sqlite3",
    ] {
        assert!(restore(&path, file).is_err(), "{file}");
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    db.0.execute_batch("PRAGMA user_version=999").unwrap();
    assert!(restore(&path, &good).is_err());
    assert_eq!(
        db.0.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        999
    );
}

#[test]
fn unreadable_library_keeps_original_bytes_and_can_list_recovery_points() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let mut db = Store::open(&path).unwrap();
    db.change(Change::Downloads(false)).unwrap();
    save(&db.0, "manual").unwrap();
    drop(db);
    fs::write(&path, b"broken file").unwrap();
    let Update::Backups(files) = run_at(root, Change::Backups, None, Some(root)).unwrap() else {
        panic!()
    };
    assert!(Store::open(&path).is_err());
    restore(&path, &files[0].name).unwrap();
    assert!(!Store::open(&path).unwrap().artwork().unwrap().1);
    let saved = fs::read_dir(root.join("backups"))
        .unwrap()
        .flatten()
        .find(|f| f.path().extension().is_some_and(|e| e == "bin"))
        .unwrap();
    assert_eq!(fs::read(saved.path()).unwrap(), b"broken file");
}

#[test]
fn backup_failure_prevents_import_and_schema_changes() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let mut db = Store::open(&path).unwrap();
    fs::write(root.join("backups"), b"occupied").unwrap();
    assert!(
        db.change(Change::Import(Arc::new(Legacy::default())))
            .is_err()
    );
    assert!(db.snapshot().unwrap().is_none());
    db.0.execute_batch(
        "DROP TABLE kinds_off; DROP TABLE programs; DROP TABLE view_layouts; DROP TABLE launch_settings; DROP TABLE game_files;
         DROP TABLE game_matches; PRAGMA user_version=2;",
    )
    .unwrap();
    drop(db);
    assert!(Store::open(&path).is_err());
    assert_eq!(
        Store::reader(&path)
            .unwrap()
            .0
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn import_and_return_to_live_create_distinct_recovery_points() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let mut db = Store::open(&path).unwrap();
    let mut profile = Legacy::default();
    profile
        .executables
        .insert("mgba".into(), root.join("unrelated.exe"));
    assert!(db.change(Change::Import(Arc::new(profile))).is_err());
    assert!(list(root).unwrap().is_empty());
    db.change(Change::Import(Arc::new(Legacy::default())))
        .unwrap();
    fs::write(root.join("library.json"), b"bad").unwrap();
    assert!(validate_live(root).is_err());
    assert!(db.snapshot().unwrap().is_some());
    fs::write(root.join("library.json"), b"[]").unwrap();
    validate_live(root).unwrap();
    db.change(Change::UseLive).unwrap();
    let files = list(root).unwrap();
    assert_eq!(files.len(), 2);
    for file in files {
        let copy = Store::reader(&root.join("backups").join(&file.name)).unwrap();
        assert_eq!(
            copy.snapshot().unwrap().is_some(),
            file.name.contains("before-live")
        );
    }
}

#[test]
fn locked_writer_cannot_be_replaced_by_restore() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("library.sqlite3");
    let mut db = Store::open(&path).unwrap();
    save(&db.0, "manual").unwrap();
    let name = list(dir.path()).unwrap().remove(0).name;
    db.change(Change::Downloads(false)).unwrap();
    db.0.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(restore(&path, &name).is_err());
    db.0.execute_batch("COMMIT").unwrap();
    assert!(!db.artwork().unwrap().1);
}

#[test]
fn v5_upgrade_and_view_layouts_store_only_non_default_and_ignore_unknown_views() {
    use crate::store::ViewLayout;
    let dir = tempdir().unwrap();
    let root = dir.path();
    let file = root.join("library.sqlite3");
    let game = root.join("Puzzle.gba");
    fs::write(&game, []).unwrap();
    let db = Store::open(&file).unwrap();
    let settings = crate::library::options::LaunchSettings {
        fullscreen: Some(true),
        ..Default::default()
    };
    db.save_launch(&game, "mgba", &settings).unwrap();
    db.0.execute_batch("DROP TABLE kinds_off; DROP TABLE programs; DROP TABLE view_layouts; PRAGMA user_version=5;")
        .unwrap();
    drop(db);

    let db = Store::open(&file).unwrap();
    let backups = list(root).unwrap();
    assert_eq!(backups.len(), 1);
    assert!(backups[0].name.contains("before-upgrade"));
    let old = Store::reader(&root.join("backups").join(&backups[0].name)).unwrap();
    assert_eq!(
        old.0
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        5
    );
    assert_eq!(
        db.launch_settings(&mut vec![]).unwrap()[&key(&game)]["mgba"],
        settings
    );

    db.save_view_layout("All games", ViewLayout::Carousel)
        .unwrap();
    db.save_view_layout("Game Boy Advance", ViewLayout::Carousel)
        .unwrap();
    db.save_view_layout("All games", ViewLayout::Grid).unwrap();
    assert!(
        db.save_view_layout("Removed Console", ViewLayout::Carousel)
            .is_err()
    );
    let count: i64 =
        db.0.query_row("SELECT COUNT(*) FROM view_layouts", [], |r| r.get(0))
            .unwrap();
    assert_eq!(count, 1);

    db.0.execute_batch(
        "INSERT INTO view_layouts VALUES ('Removed Console', 'carousel'),
         ('Favorites', 'grid'), ('Hidden', 'unknown');",
    )
    .unwrap();
    let layouts = db.view_layouts().unwrap();
    assert_eq!(layouts.len(), 1);
    assert_eq!(layouts.get("Game Boy Advance"), Some(&ViewLayout::Carousel));

    restore(&file, &backups[0].name).unwrap();
    let restored = Store::open(&file).unwrap();
    assert!(restored.view_layouts().unwrap().is_empty());
    assert_eq!(
        restored.launch_settings(&mut vec![]).unwrap()[&key(&game)]["mgba"],
        settings
    );
}

#[test]
fn v6_upgrade_adds_programs_and_a_backup_restores_them() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let exe = root.join("Game.exe");
    fs::write(&exe, []).unwrap();
    let db = Store::open(&path).unwrap();
    db.0.execute_batch("DROP TABLE kinds_off; DROP TABLE programs; PRAGMA user_version=6;")
        .unwrap();
    drop(db);

    let mut db = Store::open(&path).unwrap();
    assert!(list(root).unwrap()[0].name.contains("before-upgrade"));
    let program = crate::library::Program {
        target: exe.clone(),
        arguments: "-windowed".into(),
        start_in: Some(root.to_owned()),
    };
    db.add_programs(&[(exe.clone(), program.clone())], vec![], true)
        .unwrap();
    save(&db.0, "manual").unwrap();
    db.change(Change::RemoveFile(exe.clone())).unwrap();
    assert!(db.sources().unwrap().programs.is_empty());
    drop(db);

    let manual = list(root)
        .unwrap()
        .into_iter()
        .find(|b| b.name.contains("manual"))
        .unwrap();
    restore(&path, &manual.name).unwrap();
    let saved = Store::open(&path).unwrap().sources().unwrap().programs;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].path, exe);
    assert_eq!(*saved[0].program, program);
    assert!(saved[0].game);
}

#[test]
fn v7_upgrade_shows_everything_and_a_backup_restores_the_choice() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let path = root.join("library.sqlite3");
    let db = Store::open(&path).unwrap();
    db.0.execute_batch("DROP TABLE kinds_off; PRAGMA user_version=7;")
        .unwrap();
    drop(db);

    let mut db = Store::open(&path).unwrap();
    assert!(list(root).unwrap()[0].name.contains("before-upgrade"));
    assert!(db.kinds_off().unwrap().is_empty());
    let off = std::collections::HashSet::from(["steam", "programs"]);
    db.save_kinds_off(&off).unwrap();
    // An ID from a newer build is ignored.
    db.0.execute_batch("INSERT INTO kinds_off VALUES ('unknown');")
        .unwrap();
    assert_eq!(db.kinds_off().unwrap(), off);
    save(&db.0, "manual").unwrap();
    db.save_kinds_off(&Default::default()).unwrap();
    assert!(db.kinds_off().unwrap().is_empty());
    drop(db);

    let manual = list(root)
        .unwrap()
        .into_iter()
        .find(|b| b.name.contains("manual"))
        .unwrap();
    restore(&path, &manual.name).unwrap();
    assert_eq!(Store::open(&path).unwrap().kinds_off().unwrap(), off);
}
