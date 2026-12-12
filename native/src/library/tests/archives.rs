use super::*;
use crate::store::{Change, Location, Update};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
use std::io::Write;
use zip::{ZipWriter, write::SimpleFileOptions};

pub(super) fn pack(root: &Path, name: &str, contents: &[(&str, &str)]) -> PathBuf {
    let path = file(root, name, []);
    let output = fs::File::create(&path).unwrap();
    if name.to_ascii_lowercase().ends_with(".zip") {
        let mut writer = ZipWriter::new(output);
        for &(name, bytes) in contents {
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    } else {
        let mut writer = ArchiveWriter::new(output).unwrap();
        writer
            .push_archive_entries(
                contents
                    .iter()
                    .map(|(name, _)| ArchiveEntry::new_file(name))
                    .collect(),
                contents
                    .iter()
                    .map(|(_, bytes)| SourceReader::new(bytes.as_bytes()))
                    .collect(),
            )
            .unwrap();
        writer.finish().unwrap();
    }
    path
}

#[test]
fn direct_archives_use_the_container_and_recheck_the_member_before_launch() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "mGBA.exe", []);
    file(root, "snes9x.exe", []);
    let zip = pack(root, "roms/Pack.ZIP", &[("First.SFC", "first")]);
    let seven = pack(root, "roms/Pack.7Z", &[("Second.gba", "second")]);
    let lib = scan_root(&dir);
    assert!(lib.issues.is_empty(), "{:?}", lib.issues);
    assert_eq!(lib.games.len(), 2);
    for (index, (path, system)) in [(zip, "snes"), (seven, "gba")].into_iter().enumerate() {
        let plan = lib.plan(index).unwrap();
        assert_eq!(plan.system, system);
        assert_eq!(plan.command().unwrap().get_args().next().unwrap(), path);
        pack(root, path.to_str().unwrap(), &[("Replaced.gba", "third")]);
        assert!(plan.check().unwrap_err().contains("Scan again"));
    }
}

#[test]
fn drops_keep_one_source_and_independent_games_matches_and_edits() {
    let dir = Arc::new(tempdir().unwrap());
    let root = dir.path();
    let location = Location::Temporary(dir.clone());
    let scan = |change| {
        let Update::Scanned(lib) = location.run(change, None).unwrap() else {
            panic!()
        };
        lib
    };
    let zip = pack(
        root,
        "Games/Mix.zip",
        &[
            ("a/First.gba", "one"),
            ("b/First.gba", "two"),
            ("Third.sfc", "three"),
            ("README.md", "text"),
            ("Disc.iso", "disc"),
            ("Nested.zip", "zip"),
            ("setup.exe", "app"),
        ],
    );
    let lib = scan(Change::AddPaths(vec![zip.clone(), zip.clone()]));
    assert_eq!(lib.pending.len(), 3);
    assert_eq!(lib.sources.files, [zip]);
    let mgba = file(root, "tools/mGBA.exe", []);
    let lib = scan(Change::Emulator("mgba".into(), Some(mgba)));
    assert_eq!(lib.games.len(), 2);
    assert_eq!(lib.pending.len(), 1);
    let id = lib.games[0].path.clone();
    location
        .run(
            Change::Launch(
                0,
                id.clone(),
                "mgba".into(),
                options::LaunchSettings {
                    fullscreen: Some(true),
                    ..Default::default()
                },
            ),
            None,
        )
        .unwrap();
    location
        .run(
            Change::Edit(
                0,
                id.clone(),
                Edits {
                    favorite: Some(true),
                    ..Default::default()
                },
            ),
            None,
        )
        .unwrap();
    scan(Change::Match(
        id.clone(),
        Some(GameMatch {
            emulator: "mgba".into(),
            system: "gba".into(),
        }),
    ));
    scan(Change::AddPaths(vec![root.join("Games")]));
    let lib = scan(Change::Refresh);
    assert_eq!(lib.games.len(), 2);
    assert_eq!(lib.games[0].path, id);
    assert_eq!(lib.plan(0).unwrap().flags, ["-f"]);
    assert!(lib.plan(1).unwrap().flags.is_empty());
    assert!(lib.games[0].manual && lib.games[0].favorite);
    assert!(!lib.games[1].manual && !lib.games[1].favorite);
    assert!(!location.root().unwrap().join("roms").exists());
    assert!(!lib.recovery_needed);
    assert!(lib.command(0).is_err());
    assert!(lib.plan(0).unwrap().check().is_ok());
}

#[test]
fn extract_only_the_selected_rom_preserve_saves_and_refuse_collisions() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    for name in ["Pack.zip", "Pack.7z"] {
        let staging = root.join("temporary").join(name);
        let path = pack(
            root,
            name,
            &[
                ("Other.gb", "skip"),
                ("folder/Étoile & 星.gba", "selected"),
                ("../ignore.txt", "ignored"),
            ],
        );
        let members = archive::inspect(&path).unwrap();
        assert_eq!(members.len(), 2);
        let selected = &members[1];
        let stage = || selected.open().unwrap().stage(selected, &staging, "mgba");
        let handle = stage().unwrap();
        let rom = handle.path.clone();
        assert_eq!(rom.file_name().unwrap(), "Étoile & 星.gba");
        assert_eq!(fs::read(&rom).unwrap(), b"selected");
        assert!(!rom.with_file_name("Other.gb").exists());
        assert!(!staging.join("ignore.txt").exists());
        let save = rom.with_extension("sav");
        fs::write(&save, "save").unwrap();
        assert!(stage().is_err());
        drop(handle);
        assert!(!rom.exists());
        fs::write(&rom, "selected").unwrap();
        assert_eq!(stage().unwrap().path, rom);
        assert!(!rom.exists());
        fs::write(&rom, "unrelated").unwrap();
        assert!(stage().is_err());
        assert_eq!(fs::read(&rom).unwrap(), b"unrelated");
        assert_eq!(fs::read(&save).unwrap(), b"save");
    }
}

#[test]
fn invalid_archives_never_hide_valid_games_or_escape_the_folder() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "mGBA.exe", []);
    file(root, "roms/Good.gb", []);
    file(root, "roms/Invalid.7z", "not an archive");
    pack(root, "roms/Music.zip", &[("A.mp3", "audio")]);
    pack(
        root,
        "roms/Duplicates.zip",
        &[("a.gb", "one"), ("A.GB", "two")],
    );
    for (i, bad) in [
        "../outside.gb",
        "C:/bad.gb",
        "a:bad.gb",
        "NUL.gb",
        "/root.gb",
    ]
    .iter()
    .enumerate()
    {
        pack(root, &format!("roms/Bad{i}.zip"), &[(bad, "bad")]);
    }
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 1);
    assert!(lib.issues.is_empty(), "{:?}", lib.issues);
    let location = Location::Temporary(Arc::new(tempdir().unwrap()));
    let paths = fs::read_dir(root.join("roms"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| catalog::archive(p))
        .collect();
    let Update::Scanned(explicit) = location.run(Change::AddPaths(paths), None).unwrap() else {
        panic!()
    };
    assert_eq!(
        explicit
            .issues
            .iter()
            .filter(|m| m.contains("Skipped archive"))
            .count(),
        7
    );
    assert!(
        explicit
            .issues
            .iter()
            .any(|m| m.contains("No supported cartridge"))
    );
    assert!(!lib.recovery_needed && !root.join("outside.gb").exists());
}

#[test]
fn excessive_declared_size_and_corrupt_data_are_rejected() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let zip = pack(root, "Pack.zip", &[("Test.nes", "rom")]);
    let mut bytes = fs::read(&zip).unwrap();
    let offset = bytes.windows(4).position(|b| b == b"PK\x01\x02").unwrap();
    bytes[offset + 16] ^= 1; // central directory CRC
    fs::write(&zip, &bytes).unwrap();
    let member = archive::inspect(&zip).unwrap().pop().unwrap();
    let staging = root.join("staging");
    assert!(
        member
            .open()
            .unwrap()
            .stage(&member, &staging, "fceux")
            .is_err()
    );
    assert_eq!(fs::read_dir(staging).unwrap().count(), 0);
    bytes[offset + 24..offset + 28].copy_from_slice(&600_000_000u32.to_le_bytes());
    fs::write(&zip, &bytes).unwrap();
    assert!(archive::inspect(&zip).unwrap_err().contains("512 MiB"));
}

#[test]
fn warm_listings_avoid_reopening_archives_and_recheck_on_play_or_change() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(root, "mGBA.exe", []);
    let zip = pack(root, "roms/Pack.zip", &[("Game.gba", "first")]);
    pack(root, "roms/Pack.7z", &[("Other.gb", "second")]);
    let scan = || {
        let mut db = Store::open(&root.join("library.sqlite3")).unwrap();
        collect(root, Some(&mut db), vec![], vec![root.into()])
    };
    assert_eq!(scan().reused_archives, 0);
    let lock = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(&zip)
        .unwrap();
    let lib = scan();
    assert_eq!(lib.reused_archives, 2);
    assert_eq!(lib.games.len(), 2);
    let plan = lib.plan(0).unwrap();
    assert!(plan.check().is_err());
    drop(lock);
    plan.check().unwrap();
    pack(
        root,
        "roms/Pack.zip",
        &[("Replaced.gba", "different length")],
    );
    assert!(plan.check().is_err());
    let lib = scan();
    assert_eq!(lib.reused_archives, 1);
    assert_eq!(lib.games[1].name, "Replaced");
    let db = rusqlite::Connection::open(root.join("library.archives.sqlite3")).unwrap();
    db.execute("UPDATE listings SET members=x'ff'", []).unwrap();
    let lib = scan();
    assert!(!lib.recovery_needed && lib.issues.is_empty());
    assert_eq!(lib.reused_archives, 0);
    assert_eq!(lib.games.len(), 2);
    assert_eq!(scan().reused_archives, 2);
}

#[test]
fn cartridge_ids_from_zip_headers_survive_warm_scans() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    for exe in ["mGBA.exe", "melonDS.exe", "Project64.exe", "azahar.exe"] {
        file(root, exe, []);
    }
    let path = file(root, "roms/Pack.zip", []);
    let mut zip = ZipWriter::new(fs::File::create(path).unwrap());
    for (name, offset) in [
        ("A.gba", 172),
        ("B.nds", 12),
        ("C.v64", 59),
        ("D.3ds", 0x4356),
    ] {
        let mut data = vec![0; offset + 32];
        data[offset..offset + 4].copy_from_slice(b"ABC1");
        if name == "C.v64" {
            data[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
            for pair in data.as_chunks_mut::<2>().0 {
                pair.reverse();
            }
        }
        if name == "D.3ds" {
            data[256..260].copy_from_slice(b"NCSD");
            data[0x120] = 0x21;
            data[0x4300..0x4304].copy_from_slice(b"NCCH");
            data[0x4350..0x4356].copy_from_slice(b"CTR-P-");
        }
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap();
    let mut db = Store::open(&root.join("library.sqlite3")).unwrap();
    for hits in 0..=1 {
        let lib = collect(root, Some(&mut db), vec![], vec![root.into()]);
        assert_eq!(lib.reused_archives, hits);
        let ids: Vec<_> = lib
            .games
            .iter()
            .map(|g| crate::art::local(g, root, None).1.unwrap().key.unwrap())
            .collect();
        assert_eq!(ids, ["gba-ABC1", "ds-ABC1", "n64-ABC1", "3ds-ABC1"]);
        for i in 0..4 {
            lib.plan(i).unwrap().check().unwrap();
        }
    }
}

#[test]
fn seven_z_dictionary_limit_applies_after_a_successful_header_read() {
    let dir = tempdir().unwrap();
    let path = pack(dir.path(), "game.7z", &[("A.gba", "contents")]);
    let member = archive::inspect(&path).unwrap().pop().unwrap();
    let mut output = tempfile::tempfile().unwrap();
    let err = member
        .open()
        .unwrap()
        .extract(&member, &mut output, 1)
        .unwrap_err();
    assert!(err.contains("MaxMemLimited"), "{err}");
    assert_eq!(output.metadata().unwrap().len(), 0);
}

#[test]
fn deferred_cleanup_respects_running_sessions_saves_and_replaced_files() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("temporary");
    let path = pack(
        dir.path(),
        "Pack.zip",
        &[("A.1.gb", "rom"), ("B.gb", "other")],
    );
    let members = archive::inspect(&path).unwrap();
    let stage = |m: &archive::Member| m.open().unwrap().stage(m, &root, "mgba").unwrap();
    let age = |path: &Path| {
        let marker = path.parent().unwrap().with_added_extension("json");
        fs::File::options()
            .write(true)
            .open(marker)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH)
            .unwrap();
    };
    let first = stage(&members[0]);
    let rom = first.path.clone();
    let save = rom.with_extension("sav");
    fs::write(&save, "progress").unwrap();
    age(&rom);
    archive::sweep(&root, || Some(HashSet::new()));
    assert!(rom.exists()); // launcher still owns the lease
    first.defer_cleanup();
    drop(stage(&members[0]));
    assert!(rom.exists());
    age(&rom);
    archive::sweep(&root, || None);
    assert!(rom.exists()); // process enumeration failed
    archive::sweep(&root, || Some(HashSet::from(["mgba"])));
    assert!(rom.exists());
    let second = stage(&members[1]);
    let replaced = second.path.clone();
    second.defer_cleanup();
    age(&replaced);
    fs::write(&replaced, "replacement file").unwrap();
    fs::remove_file(path).unwrap();
    archive::sweep(&root, || Some(HashSet::new()));
    assert!(!rom.exists());
    assert_eq!(fs::read(save).unwrap(), b"progress");
    assert_eq!(fs::read(replaced).unwrap(), b"replacement file");
}

#[test]
fn adjacent_saves_follow_an_archive_rename_and_locate() {
    let dir = Arc::new(tempdir().unwrap());
    let root = dir.path();
    let location = Location::Temporary(dir.clone());
    let scan = |change| {
        let Update::Scanned(lib) = location.run(change, None).unwrap() else {
            panic!()
        };
        lib
    };
    let exe = file(root, "tools/mGBA.exe", []);
    scan(Change::Emulator("mgba".into(), Some(exe)));
    let archive = pack(
        root,
        "Games/Pack.zip",
        &[("Game.gba", "first"), ("Other.gba", "other")],
    );
    let lib = scan(Change::AddPaths(vec![root.join("Games")]));
    let staging = location.root().unwrap().join("roms");
    // The previous preview used the outer path in its directory hash.
    let old = staging.join(format!(
        "{:08x}-{:08x}",
        crc32fast::hash(key(&archive).as_bytes()),
        crc32fast::hash(b"game.gba")
    ));
    file(&old, "Game.sav", "progress");
    let play = |library: &Library| {
        let member = library.games[0].archive.as_ref().unwrap();
        member
            .open()
            .unwrap()
            .stage(member, &staging, "mgba")
            .unwrap()
    };
    let first = play(&lib);
    let folder = lib.plan(0).unwrap().rom_folder().unwrap();
    assert!(
        folder
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("Game - ")
    );
    assert_eq!(first.path.parent(), Some(folder.as_path()));
    let save = first.path.with_extension("sav");
    assert_eq!(fs::read(&save).unwrap(), b"progress");
    drop(first);
    fs::rename(archive, root.join("Games/Renamed.zip")).unwrap();
    let renamed = scan(Change::Refresh);
    assert_eq!(renamed.plan(0).unwrap().rom_folder().unwrap(), folder);
    let moved = root.join("Moved");
    fs::rename(root.join("Games"), &moved).unwrap();
    let lib = scan(Change::Locate(lib.sources.folders[0].clone(), moved));
    let next = play(&lib);
    assert_eq!(next.path.with_extension("sav"), save);
    assert_eq!(fs::read(save).unwrap(), b"progress");
}
