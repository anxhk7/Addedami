use super::*;
use crate::store::{Change, GameMatch};
use std::ffi::OsStr;

fn setup(emu: &str) -> TempDir {
    let dir = tempdir().unwrap();
    file(dir.path(), &format!("{emu}.exe"), []);
    file(dir.path(), "portable.txt", []);
    dir
}

#[test]
fn numbered_discs_group_in_numeric_order_and_launch_the_chosen_file() {
    let dir = setup("duckstation-qt");
    let root = dir.path();
    for disc in (1..=10).rev() {
        file(
            root,
            &format!("roms/Race (USA) (Disc {disc}) [Rev A].chd"),
            [],
        );
    }
    file(root, "roms/Race (Japan) (Disc 1) [Rev A].chd", []);
    file(root, "roms/Race (USA) (Disc 2) [Rev B].chd", []);
    file(root, "roms/Other/Race (USA) (Disc 2) [Rev A].chd", []);
    let mut lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 4);
    let i = lib.games.iter().position(|g| g.name == "Race").unwrap();
    let game = &lib.games[i];
    assert_eq!(game.discs.len(), 10);
    assert_eq!(game.path, game.discs[0]);
    assert_eq!(lib.plan(i).unwrap().game, game.path);
    let tenth = root.join(r"roms\Race (USA) (Disc 10) [Rev A].chd");
    assert_eq!(game.discs[9], tenth);
    lib.games[i].start_disc = Some(9);
    let cmd = lib.command(i).unwrap();
    assert!(
        cmd.get_args()
            .eq([OsStr::new("-batch"), OsStr::new("--"), tenth.as_os_str()])
    );
    fs::remove_file(tenth).unwrap();
    assert!(lib.command(i).is_err());
}

#[test]
fn bare_numbers_keep_trailing_region_and_revision_tags_in_the_group() {
    let dir = setup("duckstation-qt");
    for name in [
        "Voyage - Disk 1 (USA).chd",
        "Voyage - Disk 2 (USA).chd",
        "Voyage - Disk 1 (Japan).chd",
        "Quest Disc 01 of 2 (Europe) [Rev A].chd",
        "Quest Disc 02 of 2 (Europe) [Rev A].chd",
        "Quest Disc 02 of 2 (Europe) [Rev B].chd",
        "Trial Disc 1 Bonus (USA).chd",
        "Trial Disc 2 Bonus (USA).chd",
    ] {
        file(dir.path(), &format!("roms/{name}"), []);
    }
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 6);
    let groups: Vec<_> = lib
        .games
        .iter()
        .filter(|game| !game.discs.is_empty())
        .collect();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].name, "Quest");
    assert_eq!(groups[1].name, "Voyage");
    assert!(
        groups[0]
            .discs
            .iter()
            .all(|p| p.to_string_lossy().contains("[Rev A]"))
    );
    assert!(
        groups[1]
            .discs
            .iter()
            .all(|p| p.to_string_lossy().contains("(USA)"))
    );
}

#[test]
fn repeated_scans_ignore_music_but_report_malformed_disc_playlists() {
    let dir = setup("duckstation-qt");
    let root = dir.path();
    file(
        root,
        "roms/Soundtrack/Album.m3u",
        "\u{feff}#EXTM3U\r\n#EXTINF:10,Theme.chd\r\n01 Theme.flac\r\n02 Song.mp3\r\n",
    );
    file(root, "roms/Empty.m3u", "\n# Old.cue\n");
    file(root, "roms/Radio.m3u", "https://example.invalid/live.aac");
    file(root, "roms/Old.m3u", b"Caf\xe9.wav");
    file(root, "roms/Long.m3u", "song.ogg\n".repeat(8000));
    file(root, "roms/Mixed.m3u", "song.wav\nGame.CHD");
    file(root, "roms/Missing.m3u", "Lost.cue");
    file(root, "roms/Game.CHD", []);
    for _ in 0..2 {
        let lib = scan_root(&dir);
        assert_eq!(lib.games.len(), 1);
        assert!(lib.pending.is_empty());
        assert_eq!(lib.issues.len(), 2, "{:?}", lib.issues);
        assert!(lib.issues.iter().any(|s| s.contains("Mixed.m3u")));
        assert!(lib.issues.iter().any(|s| s.contains("Missing.m3u")));
    }
}

#[test]
fn incomplete_duplicate_and_non_disc_sets_stay_separate() {
    let dir = setup("duckstation-qt");
    file(dir.path(), "mGBA.exe", []);
    for name in [
        "Mixed (Disc 1).chd",
        "Mixed (Disc 3).chd",
        "Duplicate (Disc 1).chd",
        "Duplicate (Disc 01).chd",
        "Duplicate (Disc 2).chd",
        "Missing [Disk 1 of 3].chd",
        "Missing [Disk 2 of 3].chd",
        "Cart (Disc 1).gba",
        "Cart (Disc 2).gba",
        "Alpha - Disc 01.chd",
        "Alpha - Disc 02.chd",
        "Beta [Disk 1 of 2].chd",
        "Beta [Disk 2 of 2].chd",
    ] {
        file(dir.path(), &format!("roms/{name}"), []);
    }
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 11);
    let sets: Vec<_> = lib
        .games
        .iter()
        .filter(|g| g.discs.len() > 1)
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(sets, ["Alpha", "Beta"]);
}

#[test]
fn explicit_playlist_order_beats_numbers_and_rechecks_every_track() {
    let dir = setup("duckstation-qt");
    let root = dir.path();
    let a = file(root, "roms/CD/Étoile (Disc 1).cue", "FILE A.bin BINARY");
    let b = file(root, "roms/CD/Étoile (Disc 2).cue", "FILE B.bin BINARY");
    let track = file(root, "roms/CD/A.bin", []);
    file(root, "roms/CD/B.bin", []);
    let list = file(
        root,
        r"roms\Étoile & 星.M3U",
        "\u{feff}#EXTM3U\r\n\r\n#EXTINF:0,Second\r\nCD/Étoile (Disc 2).cue\r\n.\\CD\\Étoile (Disc 1).cue\r\n",
    );
    let mut lib = scan_root(&dir);
    assert!(lib.issues.is_empty(), "{:?}", lib.issues);
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].path, list);
    assert_eq!(lib.games[0].name, "Étoile & 星");
    assert_eq!(&*lib.games[0].discs, &[b.clone(), a.clone()]);
    let plan = lib.plan(0).unwrap();
    assert_eq!(
        plan.command().unwrap().get_args().last(),
        Some(list.as_os_str())
    );
    lib.games[0].start_disc = Some(1);
    assert_eq!(lib.plan(0).unwrap().game, a);
    fs::remove_file(&track).unwrap();
    assert!(plan.check().unwrap_err().contains("A.bin"));
    fs::write(track, []).unwrap();
    fs::write(&list, "CD/Étoile (Disc 1).cue").unwrap();
    assert!(plan.command().unwrap_err().contains("changed"));
    fs::write(&list, "Audio.mp3").unwrap();
    assert!(plan.command().unwrap_err().contains("changed"));
}

#[test]
fn invalid_playlists_leave_the_valid_disc_visible() {
    let dir = setup("duckstation-qt");
    let root = dir.path();
    let disc = file(root, "roms/Good.chd", []);
    file(root, "Outside.chd", []);
    for (i, contents) in [
        "Good.chd\n# Disc two\nMissing.bin",
        "Missing.chd",
        "../Outside.chd",
        "C:\\Outside.chd",
        "//remote/share/game.iso",
        "https://example.invalid/test.iso",
        "Good.chd\nGOOD.chd",
        "Good.chd\nBroken0.m3u",
        "Good.chd\nBad.exe",
        "Good.chd\0",
        "Good.chd:other.chd",
        "  ../Outside.chd",
        "Good.chd/",
    ]
    .iter()
    .enumerate()
    {
        file(root, &format!("roms/Broken{i}.m3u"), contents);
    }
    file(
        root,
        "roms/Big.m3u",
        format!("Good.chd\n{}", "#".repeat(65537)),
    );
    file(root, "roms/Bad.exe", []);
    let lib = scan_root(&dir);
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].path, disc);
    assert_eq!(lib.issues.len(), 14);
    assert!(lib.pending.is_empty());
}

#[test]
fn standalone_emulators_without_verified_playlist_support_receive_the_selected_disc() {
    for emulator in ["flycast", "redream", "pcsx2"] {
        let dir = setup(emulator);
        let root = dir.path();
        let a = file(root, "roms/A.chd", []);
        let b = file(root, "roms/B.chd", []);
        file(root, "roms/Set.m3u", "B.chd\nA.chd");
        let mut lib = scan_root(&dir);
        assert_eq!(lib.games.len(), 1, "{emulator}");
        for (choice, expected) in [(None, b), (Some(1), a)] {
            lib.games[0].start_disc = choice;
            let command = lib.command(0).unwrap();
            assert_eq!(
                Path::new(command.get_args().last().unwrap()),
                expected,
                "{emulator}"
            );
        }
    }
}

#[test]
fn mixed_folder_reviews_one_playlist_and_reuses_its_match_and_edits() {
    let dir = setup("duckstation-qt");
    let root = dir.path();
    let ps2 = file(root, "pcsx2.exe", []);
    let first = file(root, r"mixed\First.chd", []);
    file(root, "mixed/Other.chd", []);
    let list = file(root, "mixed/Set.m3u", "First.chd\nOther.chd");
    let mut db = Store::open(&root.join("library.sqlite3")).unwrap();
    db.change(Change::AddFolder(MIXED.into(), root.join("mixed")))
        .unwrap();
    let scan = |db: &mut Store| collect(root, Some(db), vec![], vec![root.into()]);
    let lib = scan(&mut db);
    assert!(lib.games.is_empty());
    assert_eq!(lib.pending.len(), 1);
    assert_eq!(lib.pending[0].path, list);
    assert_eq!(lib.choices(&list).count(), 2);
    db.change(Change::Match(
        list.clone(),
        Some(GameMatch {
            emulator: "pcsx2".into(),
            system: "ps2".into(),
        }),
    ))
    .unwrap();
    db.save_edit(
        &list,
        &Edits {
            title: Some("Custom".into()),
            favorite: Some(true),
            hidden: None,
            ..Default::default()
        },
    )
    .unwrap();
    let lib = scan(&mut db);
    assert!(lib.pending.is_empty());
    assert_eq!(lib.games.len(), 1);
    assert!(lib.games[0].favorite && lib.games[0].manual);
    assert_eq!(lib.games[0].name, "Custom");
    assert_eq!(lib.games[0].path, list);
    let plan = lib.plan(0).unwrap();
    assert_eq!(plan.executable, ps2);
    assert_eq!(
        plan.command().unwrap().get_args().last(),
        Some(first.as_os_str())
    );
}

#[test]
fn standalone_playlist_uses_member_headers_and_rejects_cross_console_sets() {
    let dir = setup("Dolphin");
    let root = dir.path();
    let mut image = [0; 32];
    image[..6].copy_from_slice(b"TEST01");
    image[28..].copy_from_slice(&0xc2339f3du32.to_be_bytes());
    file(root, "loose/First.iso", image);
    file(root, "loose/Second.iso", image);
    file(root, "loose/Unselected.iso", image);
    let list = file(root, "loose/Demo.m3u", "First.iso\nSecond.iso");
    let exe = root.join("Dolphin.exe");
    let location = crate::store::Location::Temporary(Arc::new(dir));
    location
        .run(Change::Emulator("dolphin".into(), Some(exe)), None)
        .unwrap();
    let crate::store::Update::Scanned(lib) = location
        .run(Change::AddPaths(vec![list.clone()]), None)
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(lib.games.len(), 1);
    assert_eq!(lib.games[0].system, "gamecube");
    assert_eq!(lib.games[0].disc_code.as_deref(), Some("TEST01"));
    assert_eq!(lib.choices(&list).count(), 1);
    let plan = lib.plan(0).unwrap();
    assert_eq!(
        plan.command().unwrap().get_args().last(),
        Some(list.as_os_str())
    );
    image[24..28].copy_from_slice(&0x5d1c9ea3u32.to_be_bytes());
    fs::write(list.with_file_name("Second.iso"), image).unwrap();
    assert!(plan.check().unwrap_err().contains("console"));
}
