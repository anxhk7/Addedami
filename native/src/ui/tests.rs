use super::preview::{Preview, key, text_positions};
use super::*;
use std::{fs, sync::Arc};

impl Preview {
    fn new() -> Self {
        let root = Arc::new(tempfile::tempdir().unwrap());
        let path = root.path();
        fs::create_dir(path.join("roms")).unwrap();
        fs::write(path.join("mGBA.exe"), []).unwrap();
        fs::write(path.join("Snes9x.exe"), []).unwrap();
        for index in 0..40 {
            fs::write(path.join(format!("roms/Game {index:02}.gba")), []).unwrap();
        }
        fs::write(path.join("roms/Final.sfc"), []).unwrap();
        let lib = library::collect(path, None, vec![], vec![path.into()]);
        let (tx, rx) = mpsc::channel();
        tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
        let mut preview = Self::isolated(root);
        preview.app.scan = Some(rx);
        preview.frame(vec![]);
        preview
    }
}

#[test]
fn import_notice_distinguishes_existing_cards_and_pending_matches() {
    let preview = Preview::new();
    let lib = &preview.app.lib;
    let mut rescanned = Library {
        games: lib.games.clone(),
        ..Default::default()
    };
    let saved = "Saved 1 file path.";
    assert_eq!(
        import_notice(lib, &rescanned, saved.into()),
        "No new cards. Saved 1 file path."
    );
    rescanned.pending.push(library::Pending {
        path: PathBuf::from("Unknown.chd"),
        reason: String::new(),
        manual: false,
    });
    assert_eq!(
        import_notice(lib, &rescanned, saved.into()),
        "No new cards. 1 file needs review. Saved 1 file path."
    );
    assert!(!import_notice(&rescanned, &rescanned, saved.into()).contains("needs review"));
}

#[test]
fn drop_adds_only_selected_files_and_mixed_folders_without_launching() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let path = root.path();
    let exe = path.join("mGBA.exe");
    let single = path.join("Selected.gba");
    let folder = path.join("Collection");
    fs::create_dir(&folder).unwrap();
    for file in [
        &exe,
        &single,
        &path.join("Not selected.gba"),
        &folder.join("Other.gb"),
    ] {
        fs::write(file, []).unwrap();
    }
    ui.app
        .location
        .run(Change::Emulator("mgba".into(), Some(exe.clone())), None)
        .unwrap();
    let size = vec2(800., 540.);
    ui.app.settings = true;
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let button = text_positions(&frame, "Add game files…")[0];
    assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(button));
    let drop_files = |ui: &mut Preview| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            dropped_files: [&single, &folder, &exe]
                .into_iter()
                .map(|path| DroppedFile {
                    path: Some(path.clone()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let _ = ui.ctx.run(raw, |ctx| ui.app.draw(ctx));
    };
    ui.app.review = true;
    drop_files(&mut ui);
    assert!(ui.app.scan.is_none());
    ui.app.review = false;
    drop_files(&mut ui);
    assert!(ui.app.scan.is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.message.is_none(), "{:?}", ui.app.message);
    assert!(ui.app.notice.as_deref().unwrap().contains("Skipped 1"));
    assert!(ui.app.notice.as_deref().unwrap().contains("2 new cards"));
    assert!(!ui.app.settings && ui.app.trusted.is_empty() && ui.app.starting.is_none());
    assert_eq!(ui.app.lib.sources.files, [single]);
    assert_eq!(ui.app.lib.sources.folders[0].path, folder);
    assert_eq!(ui.app.visible.len(), 2);
}

#[test]
fn compact_archive_cards_show_the_rom_and_extraction_plan_without_launching() {
    use std::io::Write;
    let root = Arc::new(tempfile::tempdir().unwrap());
    let path = root.path();
    fs::create_dir(path.join("roms")).unwrap();
    fs::write(path.join("mGBA.exe"), []).unwrap();
    let pack = path.join("roms/Collection.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
    for name in ["First.gba", "Second.gbc"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"rom").unwrap();
    }
    zip.finish().unwrap();
    let mut db = store::Store::open(&path.join("library.sqlite3")).unwrap();
    let lib = library::collect(path, Some(&mut db), vec![], vec![path.into()]);
    drop(db);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    let size = vec2(800., 540.);
    let frame = ui.frame_at(size, vec![]);
    assert_eq!(text_positions(&frame, "ZIP").len(), 2);
    ui.app.inspect(&ui.ctx, 1);
    ui.frame_at(size, vec![]);
    let details = ui.frame_at(size, vec![]);
    for label in [
        "Archive",
        "ROM (temporary copy for play)",
        "Second.gbc",
        "Temporary ROM and adjacent saves",
    ] {
        let rect = text_positions(&details, label)[0];
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
    }
    assert!(ui.app.trusted.is_empty() && ui.app.starting.is_none());
}

#[test]
fn compact_card_can_select_the_second_disc_without_granting_trust() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let path = root.path();
    fs::create_dir(path.join("roms")).unwrap();
    fs::write(path.join("duckstation-qt.exe"), []).unwrap();
    fs::write(path.join("portable.txt"), []).unwrap();
    fs::write(path.join("roms/A.chd"), []).unwrap();
    let second = path.join("roms/B.chd");
    fs::write(&second, []).unwrap();
    fs::write(path.join("roms/Adventure.m3u"), "A.chd\nB.chd").unwrap();
    let lib = library::collect(path, None, vec![], vec![path.into()]);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    let size = vec2(800., 540.);
    let frame = ui.frame_at(size, vec![]);
    assert_eq!(text_positions(&frame, "2 discs").len(), 1);
    let pos = text_positions(&frame, "Adventure")[0].center();
    ui.frame_at(size, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        ui.frame_at(
            size,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    let start = text_positions(&menu, "Start with")[0].center();
    ui.frame_at(size, vec![Event::PointerMoved(start)]);
    ui.frame_at(size, vec![]);
    let submenu = ui.frame_at(size, vec![]);
    let choice = text_positions(&submenu, "Disc 2   /   B.chd")[0];
    assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(choice));
    ui.click(size, choice.center());
    assert_eq!(ui.app.lib.plan(0).unwrap().game, second);
    assert!(ui.app.trusted.is_empty() && ui.app.starting.is_none());
    ui.app.launch(&ui.ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
}

#[test]
fn desktop_shortcut_requires_confirmation_and_does_not_grant_play_trust() {
    let mut ui = Preview::new();
    let store::Location::Temporary(root) = &ui.app.location else {
        unreachable!()
    };
    let desktop = root.path().join("Desktop");
    fs::create_dir(&desktop).unwrap();
    let size = vec2(800., 540.);
    let title = ui.app.lib.games[0].name.clone();
    let open = |ui: &mut Preview| {
        let frame = ui.frame_at(size, vec![]);
        let pos = text_positions(&frame, &title)[0].center();
        ui.frame_at(size, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            ui.frame_at(
                size,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        ui.frame_at(size, vec![]);
        let menu = ui.frame_at(size, vec![]);
        ui.click(
            size,
            text_positions(&menu, "Create desktop shortcut…")[0].center(),
        );
        ui.frame_at(size, vec![]);
        let modal = ui.frame_at(size, vec![]);
        assert!(matches!(
            ui.app.shortcut,
            Some(launch::Shortcut::Confirm(0))
        ));
        let button = text_positions(&modal, "Create shortcut")[0];
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(button));
        button.center()
    };
    open(&mut ui);
    ui.press(Key::Escape);
    assert!(ui.app.shortcut.is_none());
    assert_eq!(fs::read_dir(&desktop).unwrap().count(), 0);
    let pos = open(&mut ui);
    ui.click(size, pos);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.shortcut.is_some() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.notice.is_some(), "{:?}", ui.app.message);
    assert!(desktop.join(format!("{title}.lnk")).is_file());
    assert!(ui.app.trusted.is_empty() && ui.app.starting.is_none());
}

#[test]
fn compact_import_review_keeps_actions_visible_and_can_be_declined() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    let mut legacy = library::Legacy::default();
    for game in &ui.app.lib.games {
        let mut entry = library::Entry::default();
        entry.target = game.path.clone();
        entry.emulator = ui.app.lib.installs[game.install].emu.id.into();
        legacy.entries.push(entry);
    }
    legacy.skipped = 2;
    ui.app.lib.legacy = Arc::new(legacy);
    ui.app.lib.first_run = true;
    let frame = ui.frame_at(size, vec![]);
    ui.click(size, text_positions(&frame, "Review import…")[0].center());
    assert!(ui.app.review);
    ui.frame_at(size, vec![]);
    let review = ui.frame_at(size, vec![]);
    let bounds = Rect::from_min_size(Pos2::ZERO, size);
    let import = text_positions(&review, "Import snapshot")[0];
    assert!(bounds.contains_rect(import.expand(8.)));
    ui.click(size, text_positions(&review, "Close")[0].center());
    assert!(!ui.app.review && ui.app.lib.first_run);
    let frame = ui.frame_at(size, vec![]);
    ui.click(
        size,
        text_positions(&frame, "Keep reading live")[0].center(),
    );
    assert!(!ui.app.lib.first_run && !ui.app.lib.imported && ui.app.scan.is_none());
}

#[test]
fn compact_search_and_sidebar_leave_room_for_five_digit_counts() {
    let mut ui = Preview::new();
    let console = "Game Boy Advance";
    ui.app.filter = console;
    ui.app.query = "Game".into();
    ui.app.counts.insert(console, 10_000);
    let sample = ui
        .app
        .lib
        .games
        .iter()
        .find(|game| game.system == "gba")
        .unwrap()
        .clone();
    // Include one SNES game outside the console filter.
    ui.app.lib.games.resize(10_001, sample);
    ui.app.order = (0..ui.app.lib.games.len()).collect();
    ui.app.filter_games();
    assert_eq!(ui.app.visible.len(), 10_000);
    for size in [vec2(800., 540.), vec2(1180., 760.)] {
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        let names = text_positions(&frame, console);
        let counts = text_positions(&frame, "10000");
        assert_eq!(counts.len(), 2);
        for count in counts {
            let name = names
                .iter()
                .find(|r| (r.center().y - count.center().y).abs() < 1. && r.left() < count.left())
                .unwrap();
            assert!(name.right() + 6. <= count.left());
            if count.left() > 215. {
                let input = ui.ctx.read_response(Id::new(SEARCH)).unwrap().rect;
                assert!(count.right() < input.left());
                let clear = text_positions(&frame, "×")[0];
                assert!(clear.left() > input.right() && clear.right() <= size.x);
            }
        }
    }
}

#[test]
fn clearing_no_results_keeps_the_console_and_restores_focus() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    ui.app.filter = "Super Nintendo";
    ui.app.query = "nothing matches".into();
    ui.app.filter_games();
    let frame = ui.frame_at(size, vec![]);
    let pos = text_positions(&frame, "Clear search")[0].center();
    ui.click(size, pos);
    assert_eq!(ui.app.filter, "Super Nintendo");
    assert!(ui.app.query.is_empty());
    assert_eq!(ui.app.visible.len(), 1);
    assert!(ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
}

#[test]
fn scan_notes_shortcut_opens_the_issue_list_and_escape_returns_to_the_grid() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    let issue = "Games folder has moved";
    ui.app.lib.issues.push(issue.into());
    let frame = ui.frame_at(size, vec![]);
    let pos = text_positions(&frame, "Scan notes (1)")[0].center();
    ui.click(size, pos);
    assert!(ui.app.settings && ui.app.scan_notes);
    let frame = ui.frame_at(size, vec![]);
    assert_eq!(text_positions(&frame, issue).len(), 1);
    ui.press(Key::Escape);
    assert!(!ui.app.settings && ui.app.scan.is_none());
}

#[test]
fn keyboard_moves_between_real_grid_sidebar_and_consoles() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    ui.press(Key::ArrowRight);
    ui.press(Key::ArrowDown);
    assert_eq!(ui.app.cursor.pos, 6);
    ui.press(Key::End);
    assert_eq!(ui.app.cursor.pos, 40);
    ui.press(Key::Escape);
    assert_eq!(ui.app.cursor.area, Area::Sidebar);
    ui.press(Key::ArrowDown);
    assert_eq!(ui.app.filter, "Favorites");
    assert!(ui.app.visible.is_empty());
    ui.press(Key::End);
    assert_eq!(ui.app.filter, "Super Nintendo");
    ui.press(Key::ArrowRight);
    assert_eq!(ui.app.cursor.area, Area::Grid);
    assert_eq!(ui.app.visible.len(), 1);
    ui.press(Key::PageDown);
    assert_eq!(ui.app.filter, "All games");
    ui.press(Key::PageDown);
    assert_eq!(ui.app.filter, "Game Boy Advance");
    ui.press(Key::PageUp);
    assert_eq!(ui.app.filter, "All games");
}

#[test]
fn search_owns_typing_and_enter_transfers_to_results_without_launching() {
    let mut ui = Preview::new();
    ui.press(Key::End);
    ui.frame(vec![
        key(Key::F, true, Modifiers::CTRL),
        key(Key::F, false, Modifiers::CTRL),
    ]);
    assert!(ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
    ui.frame(vec![
        key(Key::F, true, Modifiers::NONE),
        Event::Text("Final".into()),
        key(Key::F, false, Modifiers::NONE),
    ]);
    assert_eq!(ui.app.visible.len(), 1);
    ui.press(Key::ArrowLeft);
    assert_eq!(ui.app.cursor.area, Area::Mouse);
    ui.frame(vec![key(Key::Enter, true, Modifiers::NONE)]);
    ui.frame(vec![key(Key::Enter, true, Modifiers::NONE)]);
    assert_eq!(ui.app.cursor.area, Area::Grid);
    assert!(ui.app.confirm.is_none());
    ui.frame(vec![key(Key::Enter, false, Modifiers::NONE)]);
    ui.press(Key::Escape);
    assert!(ui.app.query.is_empty());
    assert_eq!(ui.app.visible.len(), 41);
}

#[test]
fn retroarch_match_selects_a_core_and_requires_its_own_session_trust() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let exe = root.path().join("retroarch.exe");
    let cores = root.path().join("cores");
    fs::create_dir(&cores).unwrap();
    fs::create_dir(root.path().join("roms")).unwrap();
    let selected = cores.join("mgba_libretro.dll");
    for path in [
        &exe,
        &root.path().join("retroarch.cfg"),
        &selected,
        &cores.join("gambatte_libretro.dll"),
        &root.path().join("roms/Game.gb"),
    ] {
        fs::write(path, []).unwrap();
    }
    let size = vec2(800., 540.);
    let update = ui
        .app
        .location
        .run(Change::Emulator("retroarch".into(), Some(exe)), None)
        .unwrap();
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((update, None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame_at(size, vec![]);
    ui.app.trust_launch(0);
    assert!(!ui.app.trusted.contains(&selected));
    ui.app.matching = Some(MatchDialog::Game(0));
    ui.frame_at(size, vec![]);
    let matches = ui.frame_at(size, vec![]);
    let button = text_positions(&matches, "Game Boy    /    RetroArch / mgba")[0];
    ui.click(size, button.center());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.lib.games[0].manual);
    assert_eq!(ui.app.lib.plan(0).unwrap().core.unwrap().path, selected);
    ui.app.inspect(&ui.ctx, 0);
    ui.frame_at(size, vec![]);
    let details = ui.frame_at(size, vec![]);
    assert_eq!(text_positions(&details, "RetroArch core (-L)").len(), 1);
    ui.press(Key::Escape);
    ui.app.launch(&ui.ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
    ui.frame_at(size, vec![]);
    let trust = ui.frame_at(size, vec![]);
    assert_eq!(text_positions(&trust, selected.to_str().unwrap()).len(), 1);
    ui.press(Key::Escape);
    assert!(ui.app.starting.is_none() && !ui.app.trusted.contains(&selected));
}

#[test]
fn compact_launch_editor_saves_cancels_resets_and_requires_argument_trust() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    let index = ui
        .app
        .lib
        .games
        .iter()
        .position(|g| g.system == "gba")
        .unwrap();
    ui.app.trust_launch(index);
    let open = |ui: &mut Preview| {
        ui.app.launch_editor = Some((index, ui.app.lib.games[index].launch.clone()));
        ui.frame_at(size, vec![]);
    };
    let click = |ui: &mut Preview, label: &str| {
        let frame = ui.frame_at(size, vec![]);
        let button = text_positions(&frame, label)[0];
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(button));
        ui.click(size, button.center());
    };
    let wait = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame_at(size, vec![]);
        }
        assert!(ui.app.message.is_none());
    };
    open(&mut ui);
    click(&mut ui, "Fullscreen");
    let draft = &mut ui.app.launch_editor.as_mut().unwrap().1;
    assert_eq!(draft.fullscreen, Some(true));
    draft.arguments = "--scale".into();
    click(&mut ui, "Save settings");
    assert!(ui.app.scan.is_none());
    ui.app
        .launch_editor
        .as_mut()
        .unwrap()
        .1
        .arguments
        .push_str("\n2");
    click(&mut ui, "Save settings");
    wait(&mut ui);
    assert_eq!(
        ui.app.lib.plan(index).unwrap().flags,
        ["-f", "--scale", "2"]
    );
    ui.app.launch(&ui.ctx, index);
    assert_eq!(ui.app.confirm, Some(index));
    assert!(ui.app.starting.is_none());
    ui.press(Key::Escape);
    open(&mut ui);
    click(&mut ui, "Reset to defaults");
    click(&mut ui, "Cancel");
    assert!(ui.app.launch_editor.is_none());
    assert_eq!(ui.app.lib.games[index].launch.fullscreen, Some(true));
    open(&mut ui);
    click(&mut ui, "Reset to defaults");
    click(&mut ui, "Save settings");
    wait(&mut ui);
    assert!(ui.app.lib.plan(index).unwrap().flags.is_empty());
    let db = store::Store::open(&ui.app.location.root().unwrap().join("library.sqlite3")).unwrap();
    assert!(db.launch_settings(&mut vec![]).unwrap().is_empty());
}

#[test]
fn launch_needs_separate_trust_and_rechecks_missing_game() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    ui.press(Key::Enter);
    assert_eq!(ui.app.confirm, Some(0));
    ui.press(Key::Enter);
    assert!(ui.app.confirm.is_none() && ui.app.trusted.is_empty());
    ui.press(Key::Enter);
    ui.press(Key::ArrowRight);
    ui.press(Key::Escape);
    assert!(ui.app.trusted.is_empty());
    ui.press(Key::Enter);
    assert!(!ui.app.trust_selected);
    ui.press(Key::ArrowRight);
    fs::remove_file(&ui.app.lib.games[0].path).unwrap();
    ui.press(Key::Enter);
    assert_eq!(ui.app.trusted.len(), 1);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while ui.app.starting.is_some() {
        assert!(std::time::Instant::now() < deadline);
        ui.frame(vec![]);
    }
    assert!(ui.app.message.as_deref().unwrap().contains("moved"));
}

#[test]
fn details_do_not_launch_or_grant_trust_and_keep_the_selected_game() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    ui.press(Key::ArrowRight);
    ui.press(Key::I);
    assert!(ui.app.details.is_some());
    ui.press(Key::PageDown);
    assert_eq!(ui.app.filter, "All games");
    ui.press(Key::Escape);
    assert!(ui.app.details.is_none());
    assert!(ui.app.confirm.is_none() && ui.app.starting.is_none());
    assert!(ui.app.trusted.is_empty());
    assert_eq!(ui.app.cursor.pos, 1);
    ui.press(Key::Enter);
    assert_eq!(ui.app.confirm, Some(1));
}

#[test]
fn library_shortcuts_do_not_reach_through_settings_or_rename() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    ui.app.settings = true;
    ui.press(Key::PageDown);
    assert_eq!(ui.app.filter, "All games");
    ui.press(Key::Escape);
    assert!(!ui.app.settings);
    ui.app.rename = Some((0, "Game".into()));
    ui.press(Key::End);
    assert_eq!(ui.app.cursor.pos, 0);
    assert!(ui.app.confirm.is_none());
}

#[test]
fn escape_cancels_restore_before_closing_the_backup_list() {
    let mut ui = Preview::new();
    ui.app.settings = true;
    ui.app.backups = Some(vec![store::BackupFile {
        name: "manual.sqlite3".into(),
        bytes: 4096,
    }]);
    ui.app.restore = Some(0);
    ui.frame(vec![]);
    ui.press(Key::Escape);
    assert!(ui.app.restore.is_none() && ui.app.backups.is_some());
    assert!(ui.app.scan.is_none());
    ui.press(Key::Escape);
    assert!(ui.app.backups.is_none() && ui.app.settings);
}

#[test]
fn favorite_edit_keeps_selection_after_filter_shrinks() {
    let mut ui = Preview::new();
    ui.app.lib.games[0].favorite = true;
    ui.app.lib.games[1].favorite = true;
    ui.app.filter = "Favorites";
    ui.app.filter_games();
    ui.press(Key::End);
    assert_eq!(ui.app.cursor.pos, 1);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((
        Update::Edited(
            1,
            Edits {
                favorite: Some(false),
                ..Default::default()
            },
        ),
        None,
    )))
    .unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    assert_eq!(ui.app.visible, vec![0]);
    assert_eq!(ui.app.cursor.pos, 0);
}
