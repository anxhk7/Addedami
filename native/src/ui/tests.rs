use super::preview::{Preview, image_positions, key, text_positions};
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

fn open_submenu(ui: &mut Preview, size: Vec2, frame: &FullOutput, label: &str) -> FullOutput {
    let pos = text_positions(frame, label)
        .first()
        .unwrap_or_else(|| panic!("missing menu row {label:?} at {size:?}"))
        .center();
    ui.click(size, pos);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![])
}

/// The library's menu, from the Options button in the header.
fn library_menu(ui: &mut Preview, size: Vec2) -> FullOutput {
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    let button = options_button(ui, size).center();
    ui.click(size, button);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![])
}

fn pad(ui: &mut Preview, size: Vec2, action: Action) -> FullOutput {
    ui.app.input.test_pad = Some(action);
    ui.frame_at(size, vec![])
}

fn options_button(ui: &Preview, size: Vec2) -> Rect {
    ui.ctx
        .viewport(|v| {
            v.prev_pass
                .widgets
                .layer_ids()
                .flat_map(|layer| v.prev_pass.widgets.get_layer(layer))
                .filter(|w| {
                    w.sense.senses_click()
                        && w.rect.bottom() <= header::HEADER_HEIGHT
                        && w.rect.left() > size.x / 2.
                })
                .map(|w| w.rect)
                .next()
        })
        .expect("missing options button")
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
    // The review banner is hidden with the emulators, so the message says why.
    rescanned.off.insert("emulators");
    assert_eq!(
        import_notice(lib, &rescanned, saved.into()),
        "No new cards. 1 file needs review. Saved 1 file path. \
         Turn on Emulators in Settings > General to see everything you added."
    );
}

#[test]
fn drop_adds_only_selected_files_and_mixed_folders_without_launching() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let path = root.path();
    let exe = path.join("mGBA.exe");
    let single = path.join("Selected.gba");
    let notes = path.join("Notes.txt");
    let folder = path.join("Collection");
    fs::create_dir(&folder).unwrap();
    for file in [
        &exe,
        &single,
        &notes,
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
    ui.app.settings = Some(SettingsTab::Library);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let button = text_positions(&frame, "Add game files…")[0];
    assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(button));
    let drop_files = |ui: &mut Preview| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            dropped_files: [&single, &folder, &exe, &notes]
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
    assert!(ui.app.scan.is_none() && ui.app.adding.is_none());
    ui.app.review = false;
    drop_files(&mut ui);
    assert!(ui.app.scan.is_some());
    // The .exe waits for the Game or Program choice instead of being skipped.
    assert_eq!(ui.app.adding, Some((vec![exe.clone()], None)));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    assert!(
        ui.app.toasts.problem().is_none(),
        "{:?}",
        ui.app.toasts.problem()
    );
    assert!(ui.app.toasts.notice().unwrap().contains("Skipped 1"));
    assert!(ui.app.toasts.notice().unwrap().contains("2 new cards"));
    assert!(ui.app.settings.is_none() && ui.app.trusted.is_empty() && ui.app.starting.is_none());
    assert_eq!(ui.app.lib.sources.files, [single]);
    assert_eq!(ui.app.lib.sources.folders[0].path, folder);
    assert_eq!(ui.app.visible.len(), 2);
}

#[test]
fn added_program_asks_game_or_program_and_stays_out_of_all_games() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let exe = root.path().join("Discord.exe");
    fs::write(&exe, []).unwrap();
    let size = vec2(1180., 760.);
    ui.app.adding = Some((vec![exe.clone()], None));
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    assert!(!text_positions(&frame, "Add Discord").is_empty());
    // Add stays disabled until a choice is made.
    let add = text_positions(&frame, "Add")[0].center();
    ui.click(size, add);
    assert!(ui.app.scan.is_none() && ui.app.adding.is_some());
    let program = text_positions(&frame, "Program")[0].center();
    ui.click(size, program);
    ui.click(size, add);
    assert!(ui.app.adding.is_none() && ui.app.scan.is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame(vec![]);
    }
    assert!(
        ui.app.toasts.problem().is_none(),
        "{:?}",
        ui.app.toasts.problem()
    );
    assert_eq!(ui.app.scope.view(), "Programs");
    assert_eq!(ui.app.visible.len(), 1);
    assert_eq!(ui.app.lib.games[ui.app.visible[0]].path, exe);
    ui.app.open(Scope::default());
    assert!(ui.app.visible.is_empty());

    // A failed add drops its destination, so it can't steer a later add.
    let ctx = ui.ctx.clone();
    ui.app.add_view = Some("Programs");
    ui.app.run(
        &ctx,
        Change::AddPrograms(vec![root.path().join("Gone.exe")], true),
    );
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame(vec![]);
    }
    assert!(ui.app.toasts.problem().is_some());
    assert!(ui.app.add_view.is_none());

    // A game opens on PC and shows in All games beside the program.
    let game = root.path().join("Sonic Forces.exe");
    fs::write(&game, []).unwrap();
    ui.app.adding = Some((vec![game.clone()], None));
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    ui.click(size, text_positions(&frame, "Game")[0].center());
    ui.click(size, text_positions(&frame, "Add")[0].center());
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame(vec![]);
    }
    assert_eq!(ui.app.scope.view(), "PC");
    assert_eq!(ui.app.visible.len(), 1);
    ui.app.open(Scope::default());
    assert_eq!(ui.app.visible.len(), 1);
    assert_eq!(ui.app.lib.games[ui.app.visible[0]].path, game);
}

#[test]
fn steam_games_show_on_steam_and_all_games_and_ask_to_trust_steam() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let steam = root.path().join("Steam");
    let client = steam.join("steam.exe");
    fs::create_dir_all(steam.join(r"steamapps\common\Portal 2")).unwrap();
    fs::write(&client, []).unwrap();
    fs::write(
        steam.join(r"steamapps\appmanifest_620.acf"),
        "\"AppState\"\n{\n\"appid\" \"620\"\n\"name\" \"Portal 2\"\n\"installdir\" \"Portal 2\"\n}",
    )
    .unwrap();
    let stores = library::Stores {
        steam: vec![steam],
        ..Default::default()
    };
    let lib = library::collect_with_stores(root.path(), None, vec![], vec![], stores);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    assert_eq!(
        (ui.app.scope.view(), ui.app.visible.len()),
        ("All games", 1)
    );
    ui.app.open(Scope::Platform("Steam".into()));
    assert_eq!(ui.app.visible, [0]);

    // A store game has nothing to manage: no Move to PC or Programs.
    let size = vec2(1180., 760.);
    ui.press(Key::V);
    let card = settled_rect(&mut ui, size, 0).center();
    ui.frame_at(size, vec![Event::PointerMoved(card)]);
    for pressed in [true, false] {
        ui.frame_at(
            size,
            vec![Event::PointerButton {
                pos: card,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    assert!(text_positions(&menu, "Manage").is_empty());
    let customize = open_submenu(&mut ui, size, &menu, "Customize");
    assert!(!text_positions(&customize, "Hide game").is_empty());
    assert!(text_positions(&customize, "Move to PC").is_empty());
    assert!(text_positions(&customize, "Move to Programs").is_empty());
    ui.press(Key::Escape);
    ui.press(Key::Escape);

    // Steam's folder comes from the registry, so Play asks once per session.
    ui.app.launch(&ui.ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
    ui.frame_at(size, vec![]);
    let modal = ui.frame_at(size, vec![]);
    assert!(!text_positions(&modal, "Use this copy of Steam?").is_empty());
    let trust = text_positions(&modal, "Trust for this session and play")[0].center();
    ui.click(size, trust);
    assert!(ui.app.confirm.is_none() && ui.app.trusted.contains(&client));
}

#[test]
fn epic_games_show_on_their_tab_and_ask_to_trust_the_launcher() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let launcher = root.path().join("EpicGamesLauncher.exe");
    let (data, game) = (root.path().join("Data"), root.path().join("Fortnite"));
    fs::create_dir_all(data.join("Manifests")).unwrap();
    fs::create_dir(&game).unwrap();
    fs::write(&launcher, []).unwrap();
    let manifest = serde_json::json!({
        "AppName": "Fortnite",
        "CatalogNamespace": "fn",
        "CatalogItemId": "a1",
        "InstallLocation": game,
    });
    fs::write(data.join(r"Manifests\A.item"), manifest.to_string()).unwrap();
    let stores = library::Stores {
        epic: Some((launcher.clone(), data)),
        ..Default::default()
    };
    let lib = library::collect_with_stores(root.path(), None, vec![], vec![], stores);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    ui.app.open(Scope::Platform("Epic Games".into()));
    assert_eq!(ui.app.visible, [0]);

    let size = vec2(1180., 760.);
    ui.app.launch(&ui.ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
    ui.frame_at(size, vec![]);
    let modal = ui.frame_at(size, vec![]);
    let heading = "Use this copy of the Epic Games Launcher?";
    assert!(!text_positions(&modal, heading).is_empty());
    let trust = text_positions(&modal, "Trust for this session and play")[0].center();
    ui.click(size, trust);
    assert!(ui.app.confirm.is_none() && ui.app.trusted.contains(&launcher));
}

#[test]
fn gog_games_show_their_exe_and_arguments_before_the_first_play() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let exe = root.path().join("Game.exe");
    fs::write(&exe, []).unwrap();
    let stores = library::Stores {
        gog: vec![crate::gog::Game {
            id: 7,
            name: "Office Party".into(),
            folder: root.path().to_owned(),
            program: library::Program {
                target: exe.clone(),
                arguments: "-windowed".into(),
                start_in: None,
            },
        }],
        ..Default::default()
    };
    let lib = library::collect_with_stores(root.path(), None, vec![], vec![], stores);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    assert_eq!(
        (ui.app.scope.view(), ui.app.visible.len()),
        ("All games", 1)
    );
    ui.app.open(Scope::Platform("GOG".into()));
    assert_eq!(ui.app.visible, [0]);

    let size = vec2(1180., 760.);
    ui.app.launch(&ui.ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
    ui.frame_at(size, vec![]);
    let modal = ui.frame_at(size, vec![]);
    for text in ["Use this GOG game?", "-windowed"] {
        assert!(!text_positions(&modal, text).is_empty(), "{text}");
    }
    let trust = text_positions(&modal, "Trust for this session and play")[0].center();
    ui.click(size, trust);
    assert!(ui.app.confirm.is_none() && ui.app.trusted.contains(&exe));
}

#[test]
fn riot_games_show_on_their_tab_and_ask_to_trust_the_client() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let client = root.path().join("RiotClientServices.exe");
    fs::write(&client, []).unwrap();
    let stores = library::Stores {
        riot: Some((
            client.clone(),
            vec![crate::riot::Game {
                name: "VALORANT".into(),
                folder: root.path().to_owned(),
                icon: None,
                product: "valorant".into(),
                patchline: "live".into(),
            }],
        )),
        ..Default::default()
    };
    let lib = library::collect_with_stores(root.path(), None, vec![], vec![], stores);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    assert_eq!(
        (ui.app.scope.view(), ui.app.visible.len()),
        ("All games", 1)
    );
    ui.app.open(Scope::Platform("Riot Games".into()));
    assert_eq!(ui.app.visible, [0]);

    let size = vec2(1180., 760.);
    ui.app.launch(&ui.ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
    ui.frame_at(size, vec![]);
    let modal = ui.frame_at(size, vec![]);
    let heading = "Use this copy of the Riot Client?";
    assert!(!text_positions(&modal, heading).is_empty());
    let trust = text_positions(&modal, "Trust for this session and play")[0].center();
    ui.click(size, trust);
    assert!(ui.app.confirm.is_none() && ui.app.trusted.contains(&client));
}

#[test]
fn microsoft_store_games_show_on_their_tab_and_play_without_a_trust_prompt() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    // Not a program, so Play tries it and nothing opens.
    let explorer = root.path().join("explorer.exe");
    fs::write(&explorer, []).unwrap();
    let stores = library::Stores {
        microsoft: Some((
            explorer,
            vec![crate::microsoft::Game {
                name: "Minecraft Launcher".into(),
                app: "Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft".into(),
                icon: None,
                store_id: None,
            }],
        )),
        ..Default::default()
    };
    let lib = library::collect_with_stores(root.path(), None, vec![], vec![], stores);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    assert_eq!(
        (ui.app.scope.view(), ui.app.visible.len()),
        ("All games", 1)
    );
    ui.app.open(Scope::Platform("Microsoft Store".into()));
    assert_eq!(ui.app.visible, [0]);

    let size = vec2(1180., 760.);
    ui.app.inspect(&ui.ctx, 0);
    ui.frame_at(size, vec![]);
    let details = ui.frame_at(size, vec![]);
    let link = r"shell:AppsFolder\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft";
    assert_eq!(text_positions(&details, link).len(), 1);
    assert!(text_positions(&details, "Game folder").is_empty());
    ui.app.details = None;

    ui.app.launch(&ui.ctx, 0);
    assert!(ui.app.confirm.is_none() && ui.app.starting.is_some());
}

#[test]
fn shortcut_arguments_ask_for_trust_once_per_session() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32\\cmd.exe");
    let link = root.path().join("Quiet.lnk");
    crate::shortcut::program_link(&link, &cmd, "/c exit 0", root.path()).unwrap();
    let Ok(Update::Scanned(lib)) = ui
        .app
        .location
        .run(Change::AddPrograms(vec![link], false), None)
    else {
        panic!("expected a scan");
    };
    ui.app.lib = lib;
    let ctx = ui.ctx.clone();
    ui.app.launch(&ctx, 0);
    assert_eq!(ui.app.confirm, Some(0));
    assert!(ui.app.starting.is_none());
    ui.app.confirm = None;
    ui.app.trust_launch(0);
    ui.app.launch(&ctx, 0);
    assert!(ui.app.confirm.is_none());
    assert!(ui.app.starting.is_some());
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
    let manage = open_submenu(&mut ui, size, &menu, "Manage");
    let submenu = open_submenu(&mut ui, size, &manage, "Start with");
    let choice = text_positions(&submenu, "Disc 2: B.chd")[0];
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
        // A right-click offers it at once, as it did before submenus.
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
    // The game, its platform and emulator up front; paths only on request.
    let modal = ui.frame_at(size, vec![]);
    let plan = ui.app.lib.plan(0).unwrap();
    let path = plan.executable.display().to_string();
    let trust = format!("Only create it if you trust {}.", plan.emulator.name);
    assert!(!text_positions(&modal, &trust).is_empty());
    let system = catalog::system_name(ui.app.lib.games[0].system);
    let summary = format!("{system}  ·  {}", plan.emulator.name);
    assert!(!text_positions(&modal, &summary).is_empty(), "{summary}");
    assert!(text_positions(&modal, &path).is_empty());
    let advanced = text_positions(&modal, "Advanced details")[0].center();
    ui.click(size, advanced);
    ui.frame_at(size, vec![]);
    let modal = ui.frame_at(size, vec![]);
    assert!(!text_positions(&modal, &path).is_empty());
    // Escape cancels and writes nothing.
    ui.press(Key::Escape);
    assert!(ui.app.shortcut.is_none());
    assert_eq!(fs::read_dir(&desktop).unwrap().count(), 0);
    let pos = open(&mut ui);
    // Opened again, Advanced details start folded.
    let modal = ui.frame_at(size, vec![]);
    assert!(text_positions(&modal, &path).is_empty());
    ui.click(size, pos);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.shortcut.is_some() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    let link = desktop.join(format!("{title}.lnk"));
    let notice = ui.app.toasts.notice();
    assert_eq!(notice, Some(format!("Desktop shortcut created {title}")));
    let reveal = toast::Action::ShowInFolder(link.clone());
    assert_eq!(ui.app.toasts.action(), Some(&reveal));
    assert!(link.is_file());
    assert!(ui.app.trusted.is_empty() && ui.app.starting.is_none());
}

#[test]
fn a_settings_switch_toggles_from_its_whole_row_by_mouse_or_key() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.settings = Some(SettingsTab::General);
    ui.frame_at(size, vec![]);
    let general = ui.frame_at(size, vec![]);
    let label = text_positions(&general, "Download missing covers automatically")[0];
    let wait = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame_at(size, vec![]);
        }
    };
    let before = ui.app.lib.downloads;
    // On the label, not the switch: the row is the target.
    ui.click(size, label.center());
    wait(&mut ui);
    assert_eq!(ui.app.lib.downloads, !before);
    // Focused, Space toggles it back.
    let id = Id::new(("switch", "Download missing covers automatically"));
    ui.ctx.memory_mut(|m| m.request_focus(id));
    ui.frame_at(size, vec![]);
    ui.press(Key::Space);
    wait(&mut ui);
    assert_eq!(ui.app.lib.downloads, before);
}

#[test]
fn library_kinds_toggle_with_a_check_and_never_move() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.settings = Some(SettingsTab::General);
    ui.frame_at(size, vec![]);
    let before = ui.frame_at(size, vec![]);
    let steam = text_positions(&before, "Steam")[0];
    let gog = text_positions(&before, "GOG")[0];
    ui.click(size, steam.center());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() || !ui.app.lib.off.contains("steam") {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    ui.frame_at(size, vec![]);
    let after = ui.frame_at(size, vec![]);
    assert!(ui.app.lib.off.contains("steam"));
    assert_eq!(text_positions(&after, "Steam")[0], steam);
    assert_eq!(text_positions(&after, "GOG")[0], gog);
}

#[test]
fn dialog_buttons_sit_at_the_right_with_the_action_before_cancel() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.app.rename = Some((0, ui.app.lib.games[0].name.clone()));
    ui.frame_at(size, vec![]);
    let dialog = ui.frame_at(size, vec![]);
    let save = text_positions(&dialog, "Save title")[0];
    let cancel = text_positions(&dialog, "Cancel")[0];
    let heading = text_positions(&dialog, "Rename game")[0];
    assert!(save.right() < cancel.left(), "{save:?} {cancel:?}");
    assert!((save.center().y - cancel.center().y).abs() < 1.);
    // At the right of the dialog, under its heading.
    assert!(cancel.left() > heading.right() && cancel.top() > heading.bottom());
}

#[test]
fn toasts_stack_in_the_corner_and_leave_unless_held_or_an_error() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    let push = |ui: &mut Preview, kind, title: &str| {
        ui.app.toasts.push(kind, title);
    };
    push(&mut ui, toast::Kind::Success, "First news");
    push(&mut ui, toast::Kind::Info, "Second news");
    push(&mut ui, toast::Kind::Error, "Third news");
    push(&mut ui, toast::Kind::Warning, "Fourth news");
    ui.frame_at(size, vec![]);
    let shown = ui.frame_at(size, vec![]);
    // Three at most: the oldest made way.
    assert!(text_positions(&shown, "First news").is_empty());
    let at = |title| text_positions(&shown, title)[0];
    let (second, third, fourth) = (at("Second news"), at("Third news"), at("Fourth news"));
    // Newest nearest the corner, above the platform bar, at the right.
    assert!(second.bottom() < third.top() && third.bottom() < fourth.top());
    assert!(fourth.bottom() < size.y - bar::BAR_HEIGHT);
    assert!(fourth.left() > size.x - 360.);

    // Ten seconds on: the info and the warning are gone, the error stays.
    for _ in 0..600 {
        ui.frame_at(size, vec![]);
    }
    let later = ui.frame_at(size, vec![]);
    assert!(text_positions(&later, "Second news").is_empty());
    assert!(text_positions(&later, "Fourth news").is_empty());
    let error = text_positions(&later, "Third news")[0];

    // A toast under the pointer waits.
    push(&mut ui, toast::Kind::Success, "Held news");
    ui.frame_at(size, vec![]);
    let held = text_positions(&ui.frame_at(size, vec![]), "Held news")[0];
    ui.frame_at(size, vec![Event::PointerMoved(held.center())]);
    for _ in 0..360 {
        ui.frame_at(size, vec![]);
    }
    assert!(!text_positions(&ui.frame_at(size, vec![]), "Held news").is_empty());
    ui.frame_at(size, vec![Event::PointerMoved(pos2(20., 300.))]);
    for _ in 0..300 {
        ui.frame_at(size, vec![]);
    }
    let after = ui.frame_at(size, vec![]);
    assert!(text_positions(&after, "Held news").is_empty());

    // The error leaves with its close button, at the card's top right.
    let error = text_positions(&after, "Third news")
        .first()
        .copied()
        .unwrap_or(error);
    ui.click(size, pos2(size.x - 36., error.top() + 10.));
    for _ in 0..30 {
        ui.frame_at(size, vec![]);
    }
    assert!(text_positions(&ui.frame_at(size, vec![]), "Third news").is_empty());
    assert!(ui.app.toasts.problem().is_none());
}

#[test]
fn errors_are_never_pushed_out_and_wait_for_room_instead() {
    let mut toasts = toast::Toasts::default();
    toasts.push(toast::Kind::Success, "Saved");
    toasts.push(toast::Kind::Error, "One");
    toasts.push(toast::Kind::Warning, "Careful");
    // The success goes first, then the warning; the errors stay.
    toasts.push(toast::Kind::Error, "Two");
    assert_eq!(toasts.titles(), (vec!["One", "Careful", "Two"], vec![]));
    toasts.push(toast::Kind::Error, "Three");
    assert_eq!(toasts.titles(), (vec!["One", "Two", "Three"], vec![]));
    // With three errors up, anything new waits, and a repeat is not a copy.
    toasts.push(toast::Kind::Error, "Four");
    toasts.push(toast::Kind::Success, "Done");
    toasts.push(toast::Kind::Error, "Four");
    toasts.push(toast::Kind::Error, "Two");
    let waiting = vec!["Four", "Done"];
    assert_eq!(toasts.titles(), (vec!["One", "Three", "Two"], waiting));
}

#[test]
fn a_controller_reaches_toasts_from_settings_without_them_taking_focus() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let tap = |ui: &mut Preview, k| {
        ui.frame_at(
            size,
            vec![
                key(k, true, Modifiers::NONE),
                key(k, false, Modifiers::NONE),
            ],
        )
    };
    ui.frame_at(size, vec![]);
    tap(&mut ui, Key::ArrowDown);
    let settings = ui.app.stops() - 1;
    ui.app.cursor.bar(settings);
    ui.frame_at(size, vec![]);
    for title in ["One", "Two", "Three", "Four"] {
        ui.app.toasts.push(toast::Kind::Error, title);
    }
    ui.frame_at(size, vec![]);
    // A new toast leaves focus where it was.
    assert_eq!(ui.app.cursor.area, Area::Bar);
    assert_eq!(ui.app.cursor.stop, settings);

    // Right from Settings: the newest. Up to older ones, Down back.
    tap(&mut ui, Key::ArrowRight);
    assert_eq!(ui.app.cursor.area, Area::Toast);
    let hints = tap(&mut ui, Key::ArrowUp);
    assert!(!text_positions(&hints, "Dismiss").is_empty());
    // Back dismisses the focused one; the error waiting takes its room.
    tap(&mut ui, Key::Escape);
    for _ in 0..30 {
        ui.frame_at(size, vec![]);
    }
    assert_eq!(
        ui.app.toasts.titles(),
        (vec!["One", "Three", "Four"], vec![])
    );
    // Focus moved to a neighbor, which stays while focused.
    for _ in 0..3 {
        tap(&mut ui, Key::Escape);
        for _ in 0..30 {
            ui.frame_at(size, vec![]);
        }
    }
    // The last one gone, focus is back on Settings.
    assert_eq!(ui.app.toasts.titles(), (vec![], vec![]));
    assert_eq!(ui.app.cursor.area, Area::Bar);
    assert_eq!(ui.app.cursor.stop, settings);

    // Enter runs the action; Left returns to Settings.
    ui.app.toasts.push(toast::Kind::Success, "Done");
    ui.app
        .toasts
        .push(toast::Kind::Info, "Desktop shortcut created")
        .action(
            "Show in folder",
            toast::Action::ShowInFolder(PathBuf::from("missing.lnk")),
        );
    ui.frame_at(size, vec![]);
    tap(&mut ui, Key::ArrowRight);
    let hints = ui.frame_at(size, vec![]);
    assert!(!text_positions(&hints, "Show in folder").is_empty());
    tap(&mut ui, Key::Enter);
    assert_eq!(ui.app.toasts.titles().0, vec!["Done"]);
    tap(&mut ui, Key::ArrowLeft);
    assert_eq!(ui.app.cursor.area, Area::Bar);
    assert_eq!(ui.app.cursor.stop, settings);
}

#[test]
fn the_shortcut_dialog_is_compact_with_its_buttons_at_the_bottom() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.shortcut = Some(launch::Shortcut::Confirm(0));
    ui.frame_at(size, vec![]);
    let modal = ui.frame_at(size, vec![]);
    let heading = text_positions(&modal, "Create desktop shortcut")[0];
    let create = text_positions(&modal, "Create shortcut")[0];
    let cancel = text_positions(&modal, "Cancel")[0];
    let advanced = text_positions(&modal, "Advanced details")[0];
    // The action comes first, Cancel at the right, on one row under the rest.
    assert!(create.right() < cancel.left());
    assert!((create.center().y - cancel.center().y).abs() < 1.);
    assert!(advanced.bottom() < create.top());
    assert!(
        create.bottom() - heading.top() < 320.,
        "{heading:?} {create:?}"
    );
}

#[test]
fn compact_import_review_keeps_actions_visible_and_can_be_declined() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    let mut legacy = library::Legacy::default();
    for game in &ui.app.lib.games {
        let mut entry = library::Entry::default();
        entry.target = game.path.clone();
        entry.emulator = ui.app.lib.installs[game.install().unwrap()].emu.id.into();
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
fn search_and_shortcuts_stay_aligned_at_compact_and_scaled_sizes() {
    let mut ui = Preview::new();
    for size in [vec2(534., 360.), vec2(800., 540.), vec2(1180., 760.)] {
        // read_response reports the previous frame's interaction rectangle.
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        let search = text_positions(&frame, "Search")[0];
        let field = ui.ctx.read_response(Id::new(SEARCH)).unwrap().rect;
        assert!(field.contains_rect(search), "{search:?} in {field:?}");
        assert!((search.center().y - field.center().y).abs() < 1.);
        let options = options_button(&ui, size);
        assert!(options.right() <= size.x);
        assert!(!options.intersects(field));
    }
    let size = vec2(800., 540.);
    ui.app.cursor.grid();
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let enter = text_positions(&frame, "Enter")[0];
    let play = text_positions(&frame, "Play")[0];
    assert!((enter.center().y - play.center().y).abs() < 1.);
    assert!(text_positions(&frame, "Ctrl+F").is_empty());
    assert!(text_positions(&frame, "Esc").is_empty());
    assert!(text_positions(&frame, "Platforms").is_empty());
}

#[test]
fn rename_allows_tab_to_cancel_without_saving_changes() {
    let mut ui = Preview::new();
    ui.app.rename = Some((0, "Changed title".into()));
    ui.frame(vec![]);
    ui.frame(vec![]);
    let field = ui.ctx.memory(|m| m.focused()).unwrap();
    ui.press(Key::Tab);
    ui.frame(vec![]);
    assert_ne!(ui.ctx.memory(|m| m.focused()), Some(field));
    ui.press(Key::Enter);
    assert!(ui.app.rename.is_none() && ui.app.scan.is_none());
}

#[test]
fn carousel_position_track_browses_without_launching() {
    let mut ui = Preview::new();
    ui.press(Key::V);
    let size = vec2(800., 540.);
    let last = ui.app.visible.len() - 1;
    for (at_right, expected) in [(true, last), (false, 0)] {
        ui.frame_at(size, vec![]);
        ui.frame_at(size, vec![]);
        let rect = ui
            .ctx
            .read_response(Id::new("carousel position"))
            .unwrap()
            .rect;
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
        let x = if at_right {
            rect.right() - 2.
        } else {
            rect.left() + 2.
        };
        ui.click(size, pos2(x, rect.center().y));
        assert_eq!(ui.app.cursor.pos, expected);
        assert!(ui.app.confirm.is_none() && ui.app.starting.is_none());
    }
}

#[test]
fn carousel_slider_held_between_two_games_stays_on_one() {
    let mut ui = Preview::new();
    ui.press(Key::V);
    let size = vec2(800., 540.);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    let len = ui.app.visible.len();
    let track = ui
        .ctx
        .read_response(Id::new("carousel position"))
        .unwrap()
        .rect
        .shrink2(vec2(8., 9.));
    let thumb = carousel::thumb_width(track.width(), len);
    let per_game = (track.width() - thumb) / (len - 1) as f32;
    let press = |pressed, pos| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let grabbed = pos2(track.left() + thumb / 2., track.center().y);
    ui.frame_at(size, vec![Event::PointerMoved(grabbed)]);
    ui.frame_at(size, vec![press(true, grabbed)]);
    // Slowly to the midpoint between the third and fourth games.
    let mut pos = grabbed;
    for _ in 0..50 {
        pos.x += 2.5 * per_game / 50.;
        ui.frame_at(size, vec![Event::PointerMoved(pos)]);
    }
    let held = ui.app.cursor.pos;
    assert!(held == 2 || held == 3, "{held}");
    // Held still, and with a hand's jitter, the selection never flips.
    for step in 0..120 {
        let jitter = if step % 2 == 0 { 0.4 } else { -0.4 };
        ui.frame_at(size, vec![Event::PointerMoved(pos + vec2(jitter, 0.))]);
        assert_eq!(ui.app.cursor.pos, held);
    }
    ui.frame_at(size, vec![press(false, pos)]);
    for _ in 0..30 {
        ui.frame_at(size, vec![]);
    }
    assert_eq!(ui.app.cursor.pos, held);
    // A fast drag to the end of the track lands on the last game.
    ui.frame_at(size, vec![press(true, pos)]);
    ui.frame_at(
        size,
        vec![Event::PointerMoved(pos2(track.right() + 80., pos.y))],
    );
    ui.frame_at(size, vec![press(false, pos2(track.right() + 80., pos.y))]);
    assert_eq!(ui.app.cursor.pos, len - 1);
    assert!(ui.app.confirm.is_none() && ui.app.starting.is_none());
}

#[test]
fn every_frame_of_a_slider_drag_titles_the_selected_game() {
    let mut ui = Preview::new();
    ui.press(Key::V);
    let size = vec2(800., 540.);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    let len = ui.app.visible.len();
    let track = (ui
        .ctx
        .read_response(Id::new("carousel position"))
        .unwrap()
        .rect)
        .shrink2(vec2(8., 9.));
    let stage = ui
        .ctx
        .read_response(Id::new("carousel stage"))
        .unwrap()
        .rect;
    let thumb = carousel::thumb_width(track.width(), len);
    let per_game = (track.width() - thumb) / (len - 1) as f32;
    let grabbed = pos2(track.left() + thumb / 2., track.center().y);
    ui.frame_at(size, vec![Event::PointerMoved(grabbed)]);
    ui.frame_at(
        size,
        vec![Event::PointerButton {
            pos: grabbed,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    let mut pos = grabbed;
    let mut changes = 0;
    for _ in 0..60 {
        pos.x += 3. * per_game / 60.;
        let before = ui.app.cursor.pos;
        let frame = ui.frame_at(size, vec![Event::PointerMoved(pos)]);
        let name = &ui.app.lib.games[ui.app.visible[ui.app.cursor.pos]].name;
        let titled = text_positions(&frame, name)
            .iter()
            .any(|rect| rect.top() > stage.bottom());
        assert!(titled, "the title under the covers is not {name}");
        // Drawn again only when the game changed, and only once.
        let passes = frame.platform_output.num_completed_passes;
        if ui.app.cursor.pos == before {
            assert_eq!(passes, 1);
        } else {
            assert_eq!(passes, 2);
            changes += 1;
        }
    }
    assert!(changes >= 2, "{changes}");
}

#[test]
fn sources_list_consoles_apart_from_windows() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let path = root.path();
    fs::create_dir(path.join("roms")).unwrap();
    fs::write(path.join("Snes9x.exe"), []).unwrap();
    fs::write(path.join("RMG.exe"), []).unwrap();
    fs::write(path.join("roms/Kart.sfc"), []).unwrap();
    fs::write(path.join("roms/Mario.z64"), []).unwrap();
    let steam = path.join("Steam");
    fs::create_dir_all(steam.join(r"steamapps\common\Portal 2")).unwrap();
    fs::write(steam.join("steam.exe"), []).unwrap();
    fs::write(
        steam.join(r"steamapps\appmanifest_620.acf"),
        "\"AppState\"\n{\n\"appid\" \"620\"\n\"name\" \"Portal 2\"\n\"installdir\" \"Portal 2\"\n}",
    )
    .unwrap();
    let gog_exe = path.join("GogGame.exe");
    fs::write(&gog_exe, []).unwrap();
    let stores = library::Stores {
        steam: vec![steam],
        gog: vec![crate::gog::Game {
            id: 7,
            name: "Office Party".into(),
            folder: path.to_owned(),
            program: library::Program {
                target: gog_exe,
                arguments: String::new(),
                start_in: None,
            },
        }],
        ..Default::default()
    };
    let lib = library::collect_with_stores(path, None, vec![], vec![path.into()], stores);
    let mut ui = Preview::isolated(root);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    ui.frame(vec![]);
    assert_eq!(
        ui.app.platforms,
        ["Nintendo 64", "Super Nintendo", "GOG", "Steam"]
    );
}

fn bundled_png_stems(folder: &str) -> Vec<String> {
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let files = fs::read_dir(assets.join(folder)).unwrap();
    let mut stems: Vec<_> = files
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            (path.extension() == Some("png".as_ref()))
                .then(|| path.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .collect();
    stems.sort();
    stems
}

#[test]
fn every_bundled_logo_names_a_source() {
    let names: Vec<_> = catalog::system_names().collect();
    let stems = bundled_png_stems("platforms");
    assert!(!stems.is_empty());
    let mut matched = 0;
    for stem in &stems {
        let entry = names
            .iter()
            .filter_map(|name| logos::platform(name))
            .find(|platform| platform.id == stem);
        let platform = entry.unwrap_or_else(|| panic!("no platform entry for {stem}"));
        assert!(!platform.png().is_empty(), "{stem}");
        assert!(!platform.full_name.is_empty(), "{stem}");
        matched += 1;
    }
    assert_eq!(matched, stems.len());
}

#[test]
fn every_page_icon_has_an_image() {
    let ui = Preview::new();
    assert_eq!(ui.app.page_icons.len(), store::PAGE_ICONS.len());
    for (id, _) in store::PAGE_ICONS {
        assert_eq!(ui.app.page_icons[id].texture.size(), [60, 60], "{id}");
    }
}

#[test]
fn pointing_at_a_page_shows_its_name_only_when_cut_off() {
    let mut ui = Preview::new();
    let long = "Games to finish before the summer ends next year";
    ui.app.lib.pages = ["Apps", long]
        .map(|name| store::Page {
            name: name.into(),
            icon: "library",
        })
        .into();
    ui.app.platforms.insert(0, long.into());
    ui.app.platforms.insert(0, "Apps".into());
    ui.ctx.style_mut(|s| s.interaction.tooltip_delay = 0.);
    let size = vec2(534., 360.);
    for (name, cut) in [("Apps", false), (long, true)] {
        ui.app.open(Scope::Platform(name.into()));
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        let header = frame
            .shapes
            .iter()
            .find_map(|item| {
                let Shape::Text(text) = &item.shape else {
                    return None;
                };
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                (rect.top() < header::HEADER_HEIGHT && text.galley.text().starts_with(&name[..4]))
                    .then_some(rect)
            })
            .expect(name);
        ui.frame_at(size, vec![Event::PointerMoved(header.center())]);
        for _ in 0..30 {
            ui.frame_at(size, vec![]);
        }
        let frame = ui.frame_at(size, vec![]);
        let has_tooltip = frame.shapes.iter().any(|item| {
            let Shape::Text(text) = &item.shape else {
                return false;
            };
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            text.galley.text() == name && rect.top() > header.bottom()
        });
        assert_eq!(has_tooltip, cut, "{name}");
    }
}

#[test]
fn clearing_no_results_keeps_the_console_and_restores_focus() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    ui.app.open(Scope::Platform("Super Nintendo".into()));
    ui.app.query = "nothing matches".into();
    ui.app.filter_games();
    let frame = ui.frame_at(size, vec![]);
    let pos = text_positions(&frame, "Clear search")[0].center();
    ui.click(size, pos);
    assert_eq!(ui.app.scope.platform(), Some("Super Nintendo"));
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
    for i in 0..8 {
        ui.app.lib.sources.folders.push(library::Folder {
            emulator: "mgba".into(),
            path: PathBuf::from(format!("C:\\Games\\Folder {i}")),
            recursive: false,
            removed: vec![],
        });
    }
    let frame = library_menu(&mut ui, size);
    let over = text_positions(&frame, "Switch to Carousel")[0].center();
    ui.frame_at(size, vec![Event::PointerMoved(over)]);
    ui.frame_at(
        size,
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., -300.),
            modifiers: Modifiers::NONE,
        }],
    );
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let pos = text_positions(&frame, "Scan notes (1)")[0].center();
    ui.click(size, pos);
    assert_eq!(ui.app.settings, Some(SettingsTab::Library));
    let frame = ui.frame_at(size, vec![]);
    let issues = text_positions(&frame, issue);
    assert_eq!(issues.len(), 1);
    assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(issues[0]));
    ui.press(Key::Escape);
    assert!(ui.app.settings.is_none() && ui.app.scan.is_none());
}

#[test]
fn keyboard_moves_between_real_grid_bar_and_platforms() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    let columns = ui.app.cursor.columns();
    ui.press(Key::ArrowRight);
    ui.press(Key::ArrowDown);
    assert_eq!(ui.app.cursor.pos, 1 + columns);
    ui.press(Key::End);
    assert_eq!(ui.app.cursor.pos, 40);
    ui.press(Key::ArrowDown);
    assert_eq!(ui.app.cursor.area, Area::Bar);
    ui.press(Key::ArrowUp);
    assert_eq!(ui.app.cursor.area, Area::Grid);
    ui.press(Key::Escape);
    assert_eq!(ui.app.cursor.area, Area::Bar);
    ui.press(Key::Home);
    ui.press(Key::ArrowRight);
    ui.press(Key::Enter);
    assert_eq!(ui.app.scope, Scope::Category(Category::Favorites));
    assert!(ui.app.visible.is_empty());
    ui.press(Key::ArrowLeft);
    ui.press(Key::Enter);
    assert_eq!(ui.app.scope, Scope::Category(Category::All));
    ui.press(Key::E);
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    ui.press(Key::E);
    assert_eq!(ui.app.scope.platform(), Some("Super Nintendo"));
    assert_eq!(ui.app.visible.len(), 1);
    ui.press(Key::ArrowUp);
    assert_eq!(ui.app.cursor.area, Area::Grid);
    ui.press(Key::E);
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    ui.press(Key::Q);
    assert_eq!(ui.app.scope.platform(), Some("Super Nintendo"));
    ui.press(Key::Q);
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    ui.app.open(Scope::default());
    ui.press(Key::Q);
    assert_eq!(ui.app.scope.platform(), Some("Super Nintendo"));
}

#[test]
fn a_controller_types_a_search_on_the_keypad_and_done_keeps_the_results() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    pad(&mut ui, size, Action::Search);
    assert!(ui.app.keypad.is_some());
    assert!(ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
    // From Q: down to A, right to F; up to R, right to I.
    for action in [Action::Down, Action::Right, Action::Right, Action::Right] {
        pad(&mut ui, size, action);
    }
    pad(&mut ui, size, Action::Accept);
    for action in [
        Action::Up,
        Action::Right,
        Action::Right,
        Action::Right,
        Action::Right,
    ] {
        pad(&mut ui, size, action);
    }
    pad(&mut ui, size, Action::Accept);
    assert_eq!(ui.app.query, "fi");
    assert_eq!(ui.app.visible.len(), 1);
    let caret = egui::text_edit::TextEditState::load(&ui.ctx, Id::new(SEARCH))
        .and_then(|state| state.cursor.char_range())
        .unwrap();
    assert_eq!(caret.primary.index, 2);
    // LB moves the caret, Y types a space there and X deletes it again.
    pad(&mut ui, size, Action::Previous);
    pad(&mut ui, size, Action::Search);
    assert_eq!(ui.app.query, "f i");
    pad(&mut ui, size, Action::Favorite);
    assert_eq!(ui.app.query, "fi");
    pad(&mut ui, size, Action::LeftStick);
    pad(&mut ui, size, Action::Accept);
    assert_eq!(ui.app.query, "fIi");
    pad(&mut ui, size, Action::Favorite);
    // Start is Done: the results stay.
    pad(&mut ui, size, Action::Menu);
    assert!(ui.app.keypad.is_none());
    assert!(!ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
    assert_eq!(ui.app.cursor.area, Area::Grid);
    assert_eq!((ui.app.query.as_str(), ui.app.visible.len()), ("fi", 1));
    pad(&mut ui, size, Action::Back);
    assert!(ui.app.query.is_empty());
    assert_eq!(ui.app.visible.len(), 41);
    // Spaces alone are no search once the keypad closes.
    for _ in 0..4 {
        pad(&mut ui, size, Action::Search);
    }
    assert_eq!(ui.app.query, "   ");
    pad(&mut ui, size, Action::Back);
    assert!(ui.app.keypad.is_none() && ui.app.query.is_empty());
    // Symbols show only while LT is held.
    pad(&mut ui, size, Action::Search);
    ui.app.input.test_triggers = (true, false);
    ui.frame_at(size, vec![]);
    assert_eq!(ui.app.keypad.unwrap().page, keypad::Page::Symbols);
    ui.app.input.test_triggers = (false, false);
    ui.frame_at(size, vec![]);
    assert_eq!(ui.app.keypad.unwrap().page, keypad::Page::Letters);
    // A real keyboard takes over the field and its caret.
    ui.frame_at(size, vec![Event::Text("f".into())]);
    assert!(ui.app.keypad.is_none());
    assert!(ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
    assert_eq!(ui.app.query, "f");
    // A click elsewhere takes the field and the keypad with it.
    pad(&mut ui, size, Action::Back);
    pad(&mut ui, size, Action::Search);
    assert!(ui.app.keypad.is_some());
    ui.click(size, pos2(size.x / 2., 20.));
    ui.frame_at(size, vec![]);
    assert!(ui.app.keypad.is_none());
}

/// A finger on `pos`, as egui-winit reports one: Touch events with the
/// pointer events it emulates from them.
fn tap(ui: &mut Preview, size: Vec2, pos: Pos2) -> FullOutput {
    let touch = |phase| Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos,
        force: None,
    };
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let down = vec![
        touch(egui::TouchPhase::Start),
        Event::PointerMoved(pos),
        button(true),
    ];
    ui.frame_at(size, down);
    let up = vec![
        touch(egui::TouchPhase::End),
        button(false),
        Event::PointerGone,
    ];
    ui.frame_at(size, up);
    ui.frame_at(size, vec![])
}

#[test]
fn a_tap_on_search_brings_the_keypad_without_controller_buttons() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    ui.frame_at(size, vec![]);
    let field = ui.ctx.read_response(Id::new(SEARCH)).unwrap().rect.center();
    let frame = tap(&mut ui, size, field);
    assert!(ui.app.keypad.is_some_and(|keys| keys.touch));
    assert!(ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
    assert!(text_positions(&frame, "Select").is_empty());
    let key = |frame: &FullOutput, label: &str| {
        let found = text_positions(frame, label);
        assert_eq!(found.len(), 1, "{label:?}");
        found[0].center()
    };
    let frame = tap(&mut ui, size, key(&frame, "f"));
    assert_eq!(ui.app.query, "f");
    assert!(ui.ctx.memory(|m| m.has_focus(Id::new(SEARCH))));
    // No trigger to hold: a tap switches the page, and another goes back.
    let frame = tap(&mut ui, size, key(&frame, "Symbols"));
    assert_eq!(ui.app.keypad.unwrap().page, keypad::Page::Symbols);
    let frame = tap(&mut ui, size, key(&frame, "Symbols"));
    assert_eq!(ui.app.keypad.unwrap().page, keypad::Page::Letters);
    let frame = tap(&mut ui, size, key(&frame, "i"));
    assert_eq!(ui.app.query, "fi");
    assert_eq!(ui.app.visible.len(), 1);
    tap(&mut ui, size, key(&frame, "Done"));
    assert!(ui.app.keypad.is_none());
    assert_eq!(ui.app.query, "fi");
}

#[test]
fn the_keypad_fits_and_grows_with_the_window() {
    for (size, wide) in [(vec2(800., 540.), false), (vec2(1920., 1080.), true)] {
        let mut ui = Preview::new();
        pad(&mut ui, size, Action::Search);
        let frame = ui.frame_at(size, vec![]);
        let window = Rect::from_min_size(Pos2::ZERO, size);
        for label in ["q", "p", "Backspace", "Done", "Select"] {
            let at = text_positions(&frame, label);
            assert!(
                at.len() == 1 && window.contains_rect(at[0]),
                "{label} at {size:?}"
            );
        }
        // A key is the space between the centers of Q and W.
        let x = |label| text_positions(&frame, label)[0].center().x;
        let step = x("w") - x("q");
        assert!((44.0..=46.).contains(&step) != wide, "{step} at {size:?}");
    }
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
        assert!(ui.app.toasts.problem().is_none());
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
    assert!(ui.app.toasts.problem().unwrap().contains("moved"));
}

#[test]
fn details_do_not_launch_or_grant_trust_and_keep_the_selected_game() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    ui.press(Key::ArrowRight);
    ui.press(Key::I);
    assert!(ui.app.details.is_some());
    ui.press(Key::E);
    assert_eq!(ui.app.scope, Scope::default());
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
    ui.app.settings = Some(SettingsTab::General);
    ui.press(Key::E);
    assert_eq!(ui.app.scope, Scope::default());
    ui.press(Key::Escape);
    assert!(ui.app.settings.is_none());
    ui.app.rename = Some((0, "Game".into()));
    ui.press(Key::End);
    assert_eq!(ui.app.cursor.pos, 0);
    assert!(ui.app.confirm.is_none());
}

#[test]
fn rename_waits_for_a_new_title_before_enter_saves_it() {
    let mut ui = Preview::new();
    let name = ui.app.lib.games[0].name.clone();
    // The Enter that picks Rename… in the menu reaches the dialog too.
    for same in [name.clone(), format!(" {name} "), " ".into()] {
        ui.app.rename = Some((0, same));
        ui.press(Key::Enter);
        assert!(ui.app.rename.is_some() && ui.app.scan.is_none());
    }
    let frame = ui.frame_at(vec2(800., 540.), vec![]);
    assert_eq!(text_positions(&frame, "Save title").len(), 1);
    ui.app.rename = Some((0, format!("{name} 2")));
    ui.press(Key::Enter);
    assert!(ui.app.rename.is_none() && ui.app.scan.is_some());
}

#[test]
fn escape_cancels_restore_before_closing_the_backup_list() {
    let mut ui = Preview::new();
    ui.app.settings = Some(SettingsTab::Advanced);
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
    assert!(ui.app.backups.is_none() && ui.app.settings == Some(SettingsTab::Advanced));
}

#[test]
fn favorite_edit_keeps_selection_after_filter_shrinks() {
    let mut ui = Preview::new();
    ui.app.lib.games[0].favorite = true;
    ui.app.lib.games[1].favorite = true;
    ui.app.open(Scope::Category(Category::Favorites));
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

#[test]
fn carousel_toggle_persists_across_restart_and_applies_to_every_view() {
    use crate::store::ViewLayout;
    let root = Arc::new(tempfile::tempdir().unwrap());
    let path = root.path();
    fs::create_dir(path.join("roms")).unwrap();
    fs::write(path.join("mGBA.exe"), []).unwrap();
    fs::write(path.join("Snes9x.exe"), []).unwrap();
    fs::write(path.join("roms/Alpha.gba"), []).unwrap();
    fs::write(path.join("roms/Beta.gba"), []).unwrap();
    fs::write(path.join("roms/Final.sfc"), []).unwrap();

    let wait_scan = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame(vec![]);
        }
        assert!(
            ui.app.toasts.problem().is_none(),
            "{:?}",
            ui.app.toasts.problem()
        );
    };

    let mut ui = Preview::isolated(root.clone());
    ui.app
        .location
        .run(
            Change::Emulator("mgba".into(), Some(path.join("mGBA.exe"))),
            None,
        )
        .unwrap();
    ui.app
        .location
        .run(
            Change::Emulator("snes9x".into(), Some(path.join("Snes9x.exe"))),
            None,
        )
        .unwrap();
    ui.app
        .location
        .run(Change::AddFolder("mgba".into(), path.join("roms")), None)
        .unwrap();
    ui.app
        .location
        .run(Change::AddFolder("snes9x".into(), path.join("roms")), None)
        .unwrap();
    ui.app.run(&ui.ctx, Change::Refresh);
    wait_scan(&mut ui);
    assert_eq!(ui.app.layout(), ViewLayout::Grid);

    let size = vec2(1180., 760.);
    let gba = settled_platform_rect(&mut ui, size, 0).center();
    ui.click(size, gba);
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    assert_eq!(ui.app.layout(), ViewLayout::Grid);

    let menu = library_menu(&mut ui, size);
    ui.click(
        size,
        text_positions(&menu, "Switch to Carousel")[0].center(),
    );
    assert!(ui.app.scan.is_none());
    assert_eq!(ui.app.layout(), ViewLayout::Carousel);

    // One layout applies to every category and platform.
    for scope in [
        Scope::default(),
        Scope::Category(Category::Favorites),
        Scope::Category(Category::Hidden),
        Scope::Platform("Super Nintendo".into()),
    ] {
        ui.app.open(scope);
        assert_eq!(ui.app.layout(), ViewLayout::Carousel);
    }

    // Choices made during a scan survive its result and are all saved.
    let rescanned = ui.app.location.run(Change::Refresh, None).unwrap();
    let (tx, rx) = mpsc::channel();
    ui.app.scan = Some(rx);
    ui.app.open(Scope::default());
    ui.app.set_layout(ViewLayout::Grid);
    ui.app.set_layout(ViewLayout::Carousel);
    ui.app.set_sort(store::ViewSort::Source);
    tx.send(Ok((rescanned, None))).unwrap();
    ui.frame(vec![]);
    assert_eq!(ui.app.sort(), store::ViewSort::Source);
    assert!(ui.app.scan.is_none());
    assert!(
        ui.app.toasts.problem().is_none(),
        "{:?}",
        ui.app.toasts.problem()
    );
    assert_eq!(ui.app.layout(), ViewLayout::Carousel);

    // Dropping the app waits for queued saves.
    drop(ui);

    let mut restarted = Preview::isolated(root);
    restarted.app.run(&restarted.ctx, Change::Refresh);
    wait_scan(&mut restarted);
    assert_eq!(restarted.app.scope, Scope::default());
    assert_eq!(restarted.app.sort(), store::ViewSort::Source);
    assert_eq!(restarted.app.layout(), ViewLayout::Carousel);
    for scope in [
        Scope::Category(Category::Favorites),
        Scope::Category(Category::Hidden),
        Scope::Platform("Game Boy Advance".into()),
        Scope::Platform("Super Nintendo".into()),
    ] {
        restarted.app.open(scope);
        assert_eq!(restarted.app.layout(), ViewLayout::Carousel);
    }
    restarted
        .app
        .open(Scope::Platform("Game Boy Advance".into()));
    assert_eq!(restarted.app.sort(), store::ViewSort::Name);
}

#[test]
fn carousel_right_then_enter_launches_second_game_and_asks_for_trust() {
    let mut ui = Preview::new();
    ui.press(Key::V);
    // Saving the layout must not hold up play.
    assert!(ui.app.scan.is_none());
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);
    let second = ui.app.visible[1];
    ui.press(Key::ArrowRight);
    assert_eq!(ui.app.cursor.pos, 1);
    ui.press(Key::Enter);
    assert_eq!(ui.app.confirm, Some(second));
    assert!(ui.app.trusted.is_empty() && ui.app.starting.is_none());
}

#[test]
fn layout_stays_put_when_it_could_not_be_saved() {
    let mut ui = Preview::new();
    ui.app.lib.recovery_needed = true;
    ui.press(Key::V);
    let size = vec2(1180., 760.);
    let menu = library_menu(&mut ui, size);
    ui.click(
        size,
        text_positions(&menu, "Switch to Carousel")[0].center(),
    );
    assert_eq!(ui.app.layout(), store::ViewLayout::Grid);
    ui.app.set_sort(store::ViewSort::Source);
    assert_eq!(ui.app.sort(), store::ViewSort::Name);
    assert!(ui.app.view_saver.is_none());
}

#[test]
fn by_source_groups_games_and_keeps_the_selected_one() {
    let mut ui = Preview::new();
    for size in [vec2(800., 540.), vec2(1180., 760.)] {
        let order = |ui: &Preview| -> Vec<_> {
            let games = ui.app.visible.iter().map(|&i| &ui.app.lib.games[i]);
            games
                .map(|g| (catalog::system_name(g.system), g.search.clone()))
                .collect()
        };
        let open_sort_menu = |ui: &mut Preview| {
            let menu = library_menu(ui, size);
            open_submenu(ui, size, &menu, "Sort by")
        };
        let choose_sort = |ui: &mut Preview, label: &str| {
            let submenu = open_sort_menu(ui);
            ui.click(size, text_positions(&submenu, label)[0].center());
        };
        let by_name = order(&ui);
        let mut by_source = by_name.clone();
        by_source.sort();
        assert_ne!(by_name, by_source);

        ui.app.cursor.grid();
        ui.app.cursor.pos = 3;
        let selected = ui.app.visible[3];
        choose_sort(&mut ui, "By source");
        assert_eq!(order(&ui), by_source);
        assert_eq!(ui.app.visible[ui.app.cursor.pos], selected);

        // A console's tab has one source, so Sort by leaves out By source.
        ui.app.open(Scope::Platform(by_name[0].0.into()));
        let submenu = open_sort_menu(&mut ui);
        assert!(text_positions(&submenu, "By source").is_empty());
        ui.press(Key::Escape);
        ui.press(Key::Escape);

        ui.app.open(Scope::default());
        assert_eq!(order(&ui), by_source);
        choose_sort(&mut ui, "A to Z");
        assert_eq!(order(&ui), by_name);
    }
}

#[test]
fn games_are_dragged_into_your_order_and_stay_there() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let wait = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame_at(size, vec![]);
        }
        assert!(
            ui.app.toasts.problem().is_none(),
            "{:?}",
            ui.app.toasts.problem()
        );
    };
    let at = |ui: &mut Preview, slot: usize| {
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        let name = &ui.app.lib.games[ui.app.visible[slot]].name;
        // On the cover, above the name.
        text_positions(&frame, name).last().unwrap().left_top() + vec2(20., -80.)
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    // Presses one card and holds it over another.
    let hold = |ui: &mut Preview, from: Pos2, to: Pos2| {
        ui.frame_at(size, vec![Event::PointerMoved(from)]);
        ui.frame_at(size, vec![button(from, true)]);
        ui.frame_at(size, vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        ui.frame_at(size, vec![Event::PointerMoved(to)]);
        ui.frame_at(size, vec![]);
    };
    let before = ui.app.visible.clone();
    let (first, third) = (at(&mut ui, 0), at(&mut ui, 2));

    // A sorted view stays sorted.
    hold(&mut ui, first, third);
    assert!(ui.app.carry.is_none());
    ui.frame_at(size, vec![button(third, false)]);
    assert_eq!(ui.app.visible, before);

    // Your order starts A to Z. The others make room as the card passes.
    ui.app.set_sort(store::ViewSort::Own);
    assert_eq!(ui.app.visible, before);
    hold(&mut ui, first, third);
    let mut moved = before.clone();
    let game = moved.remove(0);
    moved.insert(2, game);
    assert_eq!(ui.app.visible, moved);
    // Escape puts it back, and letting go then changes nothing.
    ui.press(Key::Escape);
    assert_eq!(ui.app.visible, before);
    ui.frame_at(size, vec![Event::PointerMoved(first), button(first, false)]);
    assert!(ui.app.carry.is_none() && ui.app.scan.is_none() && ui.app.confirm.is_none());

    hold(&mut ui, first, third);
    ui.frame_at(size, vec![button(third, false)]);
    assert!(ui.app.carry.is_none() && ui.app.confirm.is_none());
    wait(&mut ui);
    assert_eq!(ui.app.visible, moved);
    assert_eq!(ui.app.cursor.pos, 2);

    // Other views keep their own order, and search results can't be arranged.
    ui.app.scope = Scope::Platform("Game Boy Advance".into());
    ui.app.filter_games();
    assert!(ui.app.visible.is_sorted());
    ui.app.scope = Scope::default();
    ui.app.query = "Game".into();
    ui.app.filter_games();
    assert!(!ui.app.can_arrange());
    ui.app.query.clear();
    ui.app.filter_games();
    assert_eq!(ui.app.visible, moved);

    // Alt and an arrow move the selected game: along, then down a row.
    let alt = |ui: &mut Preview, arrow| {
        for pressed in [true, false] {
            ui.frame_at(size, vec![key(arrow, pressed, Modifiers::ALT)]);
        }
        wait(ui);
    };
    ui.press(Key::Home);
    let game = ui.app.visible[0];
    alt(&mut ui, Key::ArrowLeft);
    assert_eq!(ui.app.visible, moved);
    alt(&mut ui, Key::ArrowRight);
    assert_eq!((ui.app.visible[1], ui.app.cursor.pos), (game, 1));
    alt(&mut ui, Key::ArrowDown);
    let slot = 1 + ui.app.cursor.columns();
    assert_eq!((ui.app.visible[slot], ui.app.cursor.pos), (game, slot));
    let arranged = ui.app.visible.clone();

    // Held at the bottom edge, the grid scrolls to the end.
    ui.press(Key::Home);
    let game = ui.app.visible[0];
    let start = at(&mut ui, 0);
    let bottom_edge = size.y - bar::BAR_HEIGHT - 30.;
    hold(&mut ui, start, pos2(start.x, bottom_edge));
    for _ in 0..300 {
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.cursor.offset() > 500.);
    // There it rests instead of drawing on and on.
    let frame = ui.frame_at(size, vec![]);
    let rest = frame.viewport_output[&ViewportId::ROOT].repaint_delay;
    assert!(rest > std::time::Duration::ZERO, "{rest:?}");
    ui.frame_at(size, vec![button(pos2(start.x, bottom_edge), false)]);
    wait(&mut ui);
    let slot = ui.app.visible.iter().position(|&i| i == game).unwrap();
    assert!(slot + ui.app.cursor.columns() >= arranged.len(), "{slot}");

    // Moves that can't be saved go back, also if the worker stops.
    let saved = ui.app.visible.clone();
    for error in [Some("disk full"), None] {
        ui.press(Key::Home);
        let (tx, rx) = mpsc::channel();
        ui.app.scan = Some(rx);
        let order = ui.app.lib.view_orders["All games"].clone();
        ui.app
            .saved_orders
            .insert("All games".into(), Some(order.clone()));
        ui.frame_at(size, vec![key(Key::ArrowRight, true, Modifiers::ALT)]);
        ui.frame_at(size, vec![key(Key::ArrowRight, false, Modifiers::ALT)]);
        assert_ne!(ui.app.visible, saved);
        match error {
            Some(error) => tx.send(Err(error.into())).unwrap(),
            None => drop(tx),
        }
        ui.frame_at(size, vec![]);
        let message = ui.app.toasts.take_problem().unwrap();
        assert!(message.contains(error.unwrap_or("stopped unexpectedly")));
        assert_eq!(ui.app.visible, saved);
        assert_eq!(ui.app.lib.view_orders["All games"], order);
        assert!(ui.app.saved_orders.is_empty() && ui.app.scan.is_none());
    }

    // A finger scrolls the grid instead of lifting a card.
    ui.app.cursor.area = Area::Mouse;
    ui.app.filter_games();
    let start = at(&mut ui, 5);
    let touch = |phase, pos| Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(1),
        phase,
        pos,
        force: None,
    };
    let offset = ui.app.cursor.offset();
    ui.frame_at(
        size,
        vec![
            touch(TouchPhase::Start, start),
            Event::PointerMoved(start),
            button(start, true),
        ],
    );
    for step in 1..6 {
        let pos = start - vec2(0., 30. * step as f32);
        ui.frame_at(
            size,
            vec![touch(TouchPhase::Move, pos), Event::PointerMoved(pos)],
        );
        assert!(ui.app.carry.is_none());
    }
    ui.frame_at(size, vec![]);
    let lifted = ui.app.cursor.offset();
    assert!(lifted > offset + 50.);
    // It glides on when the finger lifts, then stops.
    let end = start - vec2(0., 150.);
    ui.frame_at(
        size,
        vec![
            touch(TouchPhase::End, end),
            button(end, false),
            Event::PointerGone,
        ],
    );
    for _ in 0..3 {
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.cursor.offset() > lifted + 5.);
    for _ in 0..600 {
        ui.frame_at(size, vec![]);
    }
    assert_eq!(ui.app.fling, 0.);
    assert_eq!(ui.app.visible, saved);

    // It also does once the card it started on has left the window.
    ui.app.filter_games();
    let start = at(&mut ui, 5);
    ui.frame_at(
        size,
        vec![
            touch(TouchPhase::Start, start),
            Event::PointerMoved(start),
            button(start, true),
        ],
    );
    let mut pos = start;
    let mut offsets = vec![];
    for step in 0..40 {
        // Up the window and partly back down, again and again.
        pos.y += if step % 8 < 4 { -60. } else { 20. };
        ui.frame_at(
            size,
            vec![touch(TouchPhase::Move, pos), Event::PointerMoved(pos)],
        );
        offsets.push(ui.app.cursor.offset());
    }
    assert!(offsets[39] > 700., "{offsets:?}");
    assert!((offsets[39] - offsets[31] - 160.).abs() < 1., "{offsets:?}");
    ui.frame_at(
        size,
        vec![touch(TouchPhase::Move, pos), Event::PointerMoved(pos)],
    );
    let up = pos - vec2(0., 60.);
    ui.frame_at(
        size,
        vec![touch(TouchPhase::Move, up), Event::PointerMoved(up)],
    );
    ui.frame_at(
        size,
        vec![
            touch(TouchPhase::End, up),
            button(up, false),
            Event::PointerGone,
        ],
    );
    let lifted = ui.app.cursor.offset();
    for _ in 0..3 {
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.cursor.offset() > lifted + 5.);
    assert!(ui.app.carry.is_none() && ui.app.confirm.is_none());
    assert_eq!(ui.app.visible, saved);
}

#[test]
fn saving_an_order_shows_no_scan_and_one_game_has_nothing_to_arrange() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let shows = |ui: &mut Preview, text: &str| {
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        !text_positions(&frame, text).is_empty()
    };
    let (_tx, rx) = mpsc::channel();
    ui.app.scan = Some(rx);
    ui.app.open(Scope::Category(Category::Hidden));
    assert!(shows(&mut ui, "Looking for emulators and games…"));
    ui.app.saved_orders.insert("All games".into(), None);
    assert!(shows(&mut ui, "No hidden games"));
    ui.app.saved_orders.clear();
    ui.app.scan = None;

    // An empty view keeps the pointer in charge.
    ui.app.set_sort(store::ViewSort::Own);
    ui.app.cursor.area = Area::Mouse;
    ui.frame_at(size, vec![key(Key::ArrowRight, true, Modifiers::ALT)]);
    ui.frame_at(size, vec![key(Key::ArrowRight, false, Modifiers::ALT)]);
    assert_eq!(ui.app.cursor.area, Area::Mouse);

    for (system, several) in [("snes", false), ("gba", true)] {
        ui.app
            .open(Scope::Platform(catalog::system_name(system).into()));
        ui.app.set_sort(store::ViewSort::Own);
        ui.app.cursor.grid();
        assert_eq!(ui.app.visible.len() > 1, several);
        assert_eq!(shows(&mut ui, "Alt + arrows"), several);
        assert_eq!(ui.app.can_arrange(), several);
    }
}

#[test]
fn quick_moves_are_all_kept_and_saved_even_when_closing() {
    let mut ui = Preview::new();
    ui.app.set_sort(store::ViewSort::Own);
    ui.frame(vec![]);
    ui.press(Key::Home);
    let alt = |ui: &mut Preview, arrow| {
        ui.frame(vec![key(arrow, true, Modifiers::ALT)]);
        ui.frame(vec![key(arrow, false, Modifiers::ALT)]);
    };
    let game = ui.app.visible[0];
    // The first save is still running, however fast the disk is.
    let (tx, rx) = mpsc::channel();
    ui.app.scan = Some(rx);
    ui.app.saved_orders.insert("All games".into(), None);
    for _ in 0..3 {
        alt(&mut ui, Key::ArrowRight);
    }
    assert_eq!((ui.app.visible[3], ui.app.cursor.pos), (game, 3));
    // Its end starts the save of the moves made meanwhile, and leaves a drag be.
    let first = Update::Arranged("All games".into(), vec!["older".into()]);
    tx.send(Ok((first, None))).unwrap();
    ui.frame(vec![]);
    assert_eq!((ui.app.visible[3], ui.app.cursor.pos), (game, 3));
    let saved = |ui: &Preview| {
        let root = ui.app.location.root().unwrap();
        let db = store::Store::open(&root.join("library.sqlite3")).unwrap();
        db.view_orders().unwrap().remove("All games")
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame(vec![]);
    }
    assert!(ui.app.saved_orders.is_empty());
    let order = ui.app.lib.view_orders["All games"].clone();
    assert_eq!(order[3], library::key(&ui.app.lib.games[game].saved_as()));
    assert_eq!(saved(&ui), Some(order));

    // Down from above a short last row goes to its end, and no further.
    let len = ui.app.visible.len();
    let columns = ui.app.cursor.columns();
    let last_row = (len - 1) / columns * columns;
    assert!(len - last_row < columns, "the last row must be short");
    ui.app.cursor.pos = last_row - 1;
    let game = ui.app.visible[last_row - 1];
    for _ in 0..2 {
        alt(&mut ui, Key::ArrowDown);
        assert_eq!(
            (ui.app.visible[len - 1], ui.app.cursor.pos),
            (game, len - 1)
        );
    }

    // Closing now still keeps the last move.
    alt(&mut ui, Key::ArrowLeft);
    let order = ui.app.lib.view_orders["All games"].clone();
    eframe::App::on_exit(&mut ui.app, None);
    assert_eq!(saved(&ui), Some(order));
}

#[test]
fn holding_a_card_still_at_the_edge_moves_nothing() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.set_sort(store::ViewSort::Own);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    let before = ui.app.visible.clone();
    let pos = pos2(100., size.y - bar::BAR_HEIGHT - 30.);
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    ui.frame_at(size, vec![Event::PointerMoved(pos)]);
    ui.frame_at(size, vec![button(true)]);
    for _ in 0..120 {
        ui.frame_at(size, vec![]);
    }
    assert!(ui.app.carry.is_some());
    assert_eq!(ui.app.cursor.offset(), 0.);
    ui.frame_at(size, vec![button(false)]);
    assert!(ui.app.carry.is_none() && ui.app.scan.is_none());
    assert_eq!(ui.app.visible, before);
}

#[test]
fn toggling_layout_keeps_the_same_selected_game() {
    let mut ui = Preview::new();
    ui.press(Key::Home);
    for _ in 0..3 {
        ui.press(Key::ArrowRight);
    }
    assert_eq!(ui.app.cursor.pos, 3);
    let selected_name = ui.app.lib.games[ui.app.visible[3]].name.clone();

    ui.press(Key::V);
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);
    assert_eq!(ui.app.cursor.pos, 3);
    let frame = ui.frame_at(vec2(1180., 760.), vec![]);
    assert!(!text_positions(&frame, &selected_name).is_empty());
    assert!(!text_positions(&frame, "4 / 41").is_empty());

    ui.press(Key::V);
    assert_eq!(ui.app.layout(), store::ViewLayout::Grid);
    assert_eq!(ui.app.cursor.pos, 3);
}

#[test]
fn header_controls_keep_the_same_rect_across_layouts_and_search() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let measure = |ui: &mut Preview| {
        ui.frame_at(size, vec![]);
        ui.frame_at(size, vec![]);
        (
            ui.ctx.read_response(Id::new(SEARCH)).unwrap().rect,
            options_button(ui, size),
        )
    };

    let baseline = measure(&mut ui);
    ui.press(Key::V);
    assert_eq!(measure(&mut ui), baseline);

    ui.app.query = "Game 0".into();
    ui.app.filter_games();
    assert_eq!(measure(&mut ui).1, baseline.1);

    ui.app.query = "no matches anywhere".into();
    ui.app.filter_games();
    assert_eq!(measure(&mut ui).1, baseline.1);

    ui.press(Key::V);
    assert_eq!(measure(&mut ui).1, baseline.1);
}

fn settled_platform_rect(ui: &mut Preview, size: Vec2, index: usize) -> Rect {
    let mut last = Rect::NOTHING;
    for _ in 0..120 {
        ui.frame_at(size, vec![]);
        if let Some(response) = ui.ctx.read_response(Id::new(("platform", index))) {
            if response.rect == last {
                return response.rect;
            }
            last = response.rect;
        }
    }
    panic!("the platform strip did not settle");
}

// A case's rect can be read a frame behind the selection, and cases glide when
// Windows animation effects are on. Wait until the rect stops moving.
fn settled_rect(ui: &mut Preview, size: Vec2, index: usize) -> Rect {
    let mut last = Rect::NOTHING;
    for _ in 0..120 {
        ui.frame_at(size, vec![]);
        let rect = ui
            .ctx
            .read_response(Id::new(("carousel", index)))
            .unwrap()
            .rect;
        if rect == last {
            return rect;
        }
        last = rect;
    }
    panic!("the carousel did not settle");
}

#[test]
fn carousel_mouse_click_wheel_and_context_menu_work() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.press(Key::V);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    assert!(!text_positions(&frame, "1 / 41").is_empty());

    // Clicking a side case selects it instead of launching.
    let second_index = ui.app.visible[1];
    let side = settled_rect(&mut ui, size, second_index);
    ui.click(size, pos2(side.right() - 12.0, side.center().y));
    assert_eq!(ui.app.cursor.pos, 1);
    assert!(ui.app.confirm.is_none());

    // Scrolling the wheel steps to the next case.
    let center = settled_rect(&mut ui, size, second_index).center();
    ui.frame_at(size, vec![Event::PointerMoved(center)]);
    ui.frame_at(
        size,
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            modifiers: Modifiers::NONE,
        }],
    );
    assert_eq!(ui.app.cursor.pos, 2);

    // Right-clicking opens the shared game context menu.
    let third_index = ui.app.visible[2];
    let third_center = settled_rect(&mut ui, size, third_index).center();
    ui.frame_at(size, vec![Event::PointerMoved(third_center)]);
    for pressed in [true, false] {
        ui.frame_at(
            size,
            vec![Event::PointerButton {
                pos: third_center,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    let details = text_positions(&menu, "Details…")[0].center();
    ui.click(size, details);
    assert!(ui.app.details.is_some());
    ui.press(Key::Escape);
    assert!(ui.app.details.is_none());

    // Clicking the centre case asks for session trust before launching.
    let center_rect = settled_rect(&mut ui, size, third_index);
    assert_eq!(ui.app.cursor.pos, 2);
    ui.click(size, center_rect.center());
    assert_eq!(ui.app.confirm, Some(third_index));
}

#[test]
fn dragging_the_carousel_moves_covers_without_launching() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.press(Key::V);
    ui.frame_at(size, vec![]);
    let first = ui.app.visible[0];
    let centre = settled_rect(&mut ui, size, first);
    let start = centre.center();
    // The centre case faces the viewer, so its width is the case width.
    let spacing = centre.width() * carousel::GAP;
    // Stage space above the centre case, on no case.
    let empty = pos2(start.x, centre.top() - 8.0);
    let last = ui.app.visible.len() - 1;
    // One gesture: press, move through each leg, release. Returns the cursor
    // shown while moving.
    let drag = |ui: &mut Preview, button, from: Pos2, legs: &[f32]| {
        ui.frame_at(size, vec![Event::PointerMoved(from)]);
        let press = |pressed, pos| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        ui.frame_at(size, vec![press(true, from)]);
        let mut pos = from;
        let mut cursor = CursorIcon::Default;
        for dx in legs {
            for _ in 0..20 {
                pos.x += dx / 20.0;
                let output = ui.frame_at(size, vec![Event::PointerMoved(pos)]);
                cursor = output.platform_output.cursor_icon;
            }
        }
        ui.frame_at(size, vec![press(false, pos)]);
        cursor
    };
    let primary = PointerButton::Primary;

    // A press on the centre case that moves and comes back is not a click.
    drag(&mut ui, primary, start, &[-25.0, 25.0]);
    assert_eq!(ui.app.cursor.pos, 0);
    assert!(ui.app.confirm.is_none());

    // Starting on the centre case, a drag left scrolls instead of launching.
    let cursor = drag(&mut ui, primary, start, &[-500.0]);
    let moved = ui.app.cursor.pos;
    assert!(moved >= 2, "moved {moved}");
    assert_eq!(cursor, CursorIcon::Grabbing);
    assert!(ui.app.confirm.is_none());

    // Empty stage space drags too; other buttons don't scroll or grab.
    drag(&mut ui, primary, empty, &[2.5 * spacing]);
    assert_eq!(ui.app.cursor.pos, moved - 2);
    let cursor = drag(&mut ui, PointerButton::Secondary, empty, &[-500.0]);
    assert_eq!(ui.app.cursor.pos, moved - 2);
    assert_ne!(cursor, CursorIcon::Grabbing);

    // Past either end the row stops, and a drag back in the same gesture
    // moves it again.
    drag(&mut ui, primary, start, &[2000.0]);
    assert_eq!(ui.app.cursor.pos, 0);
    drag(&mut ui, primary, start, &[2000.0, -1.5 * spacing]);
    assert_eq!(ui.app.cursor.pos, 1);
    let far = (last + 2) as f32 * spacing;
    drag(&mut ui, primary, start, &[-far, 1.5 * spacing]);
    assert_eq!(ui.app.cursor.pos, last - 1);
    assert!(ui.app.confirm.is_none());
}

#[test]
fn carousel_caption_fits_inside_the_library_margin() {
    for (size, margin, keyboard) in [
        (vec2(800., 540.), 12., false),
        (vec2(800., 540.), 12., true),
        (vec2(1180., 760.), 12., false),
        (vec2(534., 360.), 8., false),
    ] {
        let mut ui = Preview::new();
        ui.press(Key::V);
        if keyboard {
            ui.app.cursor.grid();
        }
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        let counter = text_positions(&frame, "1 / 41")[0];
        let track = ui
            .ctx
            .read_response(Id::new("carousel position"))
            .unwrap()
            .rect;
        let limit = if keyboard {
            // Controls hint bar sits above the bottom bar.
            text_positions(&frame, "Enter")[0].top() - 8.
        } else {
            size.y - bar::BAR_HEIGHT - margin
        };
        assert!(
            counter.bottom() <= limit,
            "{size:?} kb={keyboard}: counter {counter:?} vs {limit}"
        );
        assert!(
            track.bottom() <= limit,
            "{size:?} kb={keyboard}: track {track:?} vs {limit}"
        );
    }
}

#[test]
fn welcome_banner_glow_stays_clipped_inside_its_card() {
    let mut ui = Preview::new();
    ui.app.lib.first_run = true;
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let welcome_title = text_positions(&frame, "Welcome to Addedami")[0];
    // The header names the selected game's platform, so find it by its search field.
    let header_title = text_positions(&frame, "Search")[0];
    // Every radial glow fan emitted inside the Welcome card must clip below the library header.
    let card_glows: Vec<_> = frame
        .shapes
        .iter()
        .filter(|s| {
            matches!(&s.shape, Shape::Mesh(m) if m.vertices.len() == 34)
                && s.clip_rect.top() > header_title.bottom()
                && s.clip_rect.top() <= welcome_title.top()
        })
        .collect();
    assert!(!card_glows.is_empty());
    for glow in card_glows {
        assert!(
            glow.clip_rect.top() >= header_title.bottom(),
            "{:?}",
            glow.clip_rect
        );
    }
}

#[test]
fn renaming_an_added_program_looks_for_its_cover_again() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let exe = root.path().join("soh.exe");
    fs::write(&exe, []).unwrap();
    let Ok(Update::Scanned(mut lib)) = ui
        .app
        .location
        .run(Change::AddPrograms(vec![exe], true), None)
    else {
        panic!("expected a scan");
    };
    // Covers the old app downloaded, so nothing needs the network.
    lib.database = None;
    lib.covers = root.path().join("old");
    fs::create_dir(&lib.covers).unwrap();
    for (game, side) in [
        ("the legend of zelda ocarina of time", 8),
        ("super mario 64", 16),
    ] {
        image::RgbaImage::new(side, side)
            .save_with_format(
                lib.covers.join(format!("n64-~{game}.jpg")),
                image::ImageFormat::Png,
            )
            .unwrap();
    }
    ui.app.art = Some(Thumbnails::new(&lib));
    ui.app.lib = lib;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    for (title, side) in [("Ship of Harkinian", 8), ("sm64coopdx", 16)] {
        let edits = store::Edits {
            title: Some(title.into()),
            ..Default::default()
        };
        let (tx, rx) = mpsc::channel();
        tx.send(Ok((Update::Edited(0, edits), None))).unwrap();
        ui.app.scan = Some(rx);
        ui.app.order = vec![0];
        while ui.app.art.as_ref().unwrap().profile(0..1) != (true, side * side * 4) {
            assert!(std::time::Instant::now() < deadline, "{title}");
            ui.frame(vec![]);
            thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

#[test]
fn kind_chips_hide_cards_everywhere_and_are_remembered() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let file = |name: &str| {
        let path = root.path().join(name);
        fs::write(&path, []).unwrap();
        path
    };
    let location = ui.app.location.clone();
    let save = |change| location.run(change, None).unwrap();
    save(Change::Emulator("mgba".into(), Some(file("mGBA.exe"))));
    save(Change::AddPaths(vec![file("Puzzle.gba")]));
    save(Change::AddPrograms(
        vec![file("soh.exe"), file("Sonic Forces.exe")],
        true,
    ));
    save(Change::AddPrograms(vec![file("Discord.exe")], false));
    let wait = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame(vec![]);
        }
        assert!(
            ui.app.toasts.problem().is_none(),
            "{:?}",
            ui.app.toasts.problem()
        );
    };
    let names = |ui: &Preview| -> Vec<_> {
        let games = ui.app.visible.iter().map(|&i| &ui.app.lib.games[i]);
        games.map(|g| g.name.clone()).collect()
    };
    let ctx = ui.ctx.clone();
    ui.app.run(&ctx, Change::Refresh);
    wait(&mut ui);
    assert_eq!(names(&ui), ["Puzzle", "soh", "Sonic Forces"]);

    // The first-run welcome asks, and its chips fit the smallest window.
    let size = vec2(800., 540.);
    ui.app.lib.first_run = true;
    let frame = ui.frame_at(size, vec![]);
    let chips = |frame: &FullOutput| {
        library::KINDS.map(|(_, label)| {
            text_positions(frame, label)
                .into_iter()
                .find(|r| r.bottom() < size.y - bar::BAR_HEIGHT)
                .expect(label)
        })
    };
    let before = chips(&frame);
    for chip in before {
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(chip));
    }
    ui.click(size, text_positions(&frame, "PC ports")[0].center());
    wait(&mut ui);
    // Turning one off moves none of them.
    assert_eq!(chips(&ui.frame_at(size, vec![])), before);
    assert_eq!(names(&ui), ["Puzzle", "Sonic Forces"]);
    assert_eq!(ui.app.counts.get("PC"), Some(&1));
    ui.app.lib.first_run = false;

    // Settings has the same chips. A platform with nothing left falls back.
    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    ui.app.settings = Some(SettingsTab::General);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    ui.click(
        size,
        text_positions(&frame, "Emulators").last().unwrap().center(),
    );
    wait(&mut ui);
    assert_eq!(ui.app.scope, Scope::default());
    assert_eq!(names(&ui), ["Sonic Forces"]);
    assert_eq!(ui.app.visible.len(), 1);

    // A restart remembers, and an add that stays out of sight says why.
    let mut ui = Preview::isolated(root.clone());
    ui.app.run(&ctx, Change::Refresh);
    wait(&mut ui);
    assert_eq!(names(&ui), ["Sonic Forces"]);
    ui.app.run(&ctx, Change::AddPaths(vec![file("Racer.gba")]));
    wait(&mut ui);
    assert_eq!(names(&ui), ["Sonic Forces"]);
    let notice = ui.app.toasts.notice().unwrap();
    assert!(notice.contains("Turn on Emulators in"), "{notice}");

    // Turning a kind back on brings its cards back.
    ui.app.run(&ctx, Change::Show(HashSet::new()));
    wait(&mut ui);
    assert_eq!(names(&ui), ["Puzzle", "Racer", "soh", "Sonic Forces"]);

    // Favorites and Hidden leave out what is turned off.
    let edit = |ui: &mut Preview, name: &str, edits| {
        let index = ui.app.lib.games.iter().position(|g| g.name == name);
        let index = index.expect(name);
        let path = ui.app.lib.games[index].path.clone();
        ui.app.run(&ctx, Change::Edit(index, path, edits));
        wait(ui);
    };
    let favorite = Edits {
        favorite: Some(true),
        ..Default::default()
    };
    let hidden = Edits {
        hidden: Some(true),
        ..Default::default()
    };
    edit(&mut ui, "soh", favorite);
    edit(&mut ui, "Racer", hidden);
    assert_eq!((ui.app.favorites, ui.app.hidden), (1, 1));
    ui.app
        .run(&ctx, Change::Show(HashSet::from(["emulators", "ports"])));
    wait(&mut ui);
    assert_eq!((ui.app.favorites, ui.app.hidden), (0, 0));
    for category in [Category::Favorites, Category::Hidden] {
        ui.app.open(Scope::Category(category));
        assert!(ui.app.visible.is_empty(), "{category:?}");
    }
    ui.app.open(Scope::default());
    assert_eq!(names(&ui), ["Sonic Forces"]);

    // A new name can make a card a port, which is turned off.
    let port = Edits {
        title: Some("Sonic Project-06".into()),
        ..Default::default()
    };
    edit(&mut ui, "Sonic Forces", port);
    assert!(ui.app.visible.is_empty());

    // With nothing in Hidden either, the empty library leads to the chips.
    let frame = ui.frame_at(size, vec![]);
    assert!(text_positions(&frame, "Show hidden games").is_empty());
    let mut found = text_positions(&frame, "Settings").into_iter();
    let button = found
        .find(|r| r.bottom() < size.y - bar::BAR_HEIGHT)
        .unwrap();
    ui.click(size, button.center());
    assert_eq!(ui.app.settings, Some(SettingsTab::Library));
}

#[test]
fn pages_hold_games_moved_to_them_and_give_them_back() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    let file = |name: &str| {
        let path = root.path().join(name);
        fs::write(&path, []).unwrap();
        path
    };
    let location = ui.app.location.clone();
    let save = |change| location.run(change, None).unwrap();
    save(Change::Emulator("mgba".into(), Some(file("mGBA.exe"))));
    save(Change::AddPaths(vec![
        file("Puzzle.gba"),
        file("Racer.gba"),
    ]));
    save(Change::AddPrograms(vec![file("Discord.exe")], false));
    let wait = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame(vec![]);
        }
        assert!(
            ui.app.toasts.problem().is_none(),
            "{:?}",
            ui.app.toasts.problem()
        );
    };
    let names = |ui: &Preview| -> Vec<_> {
        let games = ui.app.visible.iter().map(|&i| &ui.app.lib.games[i]);
        games.map(|g| g.name.clone()).collect()
    };
    let open = |ui: &mut Preview, tab: &str| {
        let scope = match tab {
            "All games" => Scope::default(),
            "Favorites" => Scope::Category(Category::Favorites),
            "Hidden" => Scope::Category(Category::Hidden),
            platform => Scope::Platform(platform.into()),
        };
        ui.app.open(scope);
    };
    let find = |ui: &Preview, name: &str| {
        let mut games = ui.app.lib.games.iter();
        games.position(|g| g.name == name).unwrap()
    };
    let page_names = |ui: &Preview| -> Vec<_> {
        let pages = ui.app.lib.pages.iter();
        pages.map(|page| page.name.clone()).collect()
    };
    let size = vec2(800., 540.);
    let shown = |ui: &mut Preview, label: &str| {
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        text_positions(&frame, label).last().copied()
    };
    let click = |ui: &mut Preview, label: &str| {
        let pos = shown(ui, label).expect(label).center();
        ui.click(size, pos);
    };
    let menu = |ui: &mut Preview, at: Pos2| {
        ui.frame_at(size, vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            let event = Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            ui.frame_at(size, vec![event]);
        }
    };
    let platform_tile = |ui: &mut Preview, name: &str| {
        let idx = ui.app.platforms.iter().position(|p| p == name).expect(name);
        settled_platform_rect(ui, size, idx).center()
    };
    let ctx = ui.ctx.clone();
    ui.app.run(&ctx, Change::Refresh);
    wait(&mut ui);

    // Right-clicking empty space opens View options to create a page, then opens it empty.
    menu(&mut ui, pos2(size.x - 60., size.y - bar::BAR_HEIGHT - 40.));
    click(&mut ui, "New page…");
    ui.frame_at(size, vec![Event::Text("Steam".into())]);
    ui.press(Key::Enter);
    assert!(ui.app.page_dialog.is_some() && ui.app.scan.is_none());
    assert!(shown(&mut ui, "Addedami has its own tab with that name.").is_some());
    ui.frame_at(size, vec![Event::Text(" Deck".into())]);
    click(&mut ui, "Create");
    wait(&mut ui);
    assert!(ui.app.page_dialog.is_none());
    assert_eq!(ui.app.scope.view(), "Steam Deck");
    assert!(shown(&mut ui, "Nothing to show on this page").is_some());

    // A card's menu moves it there. It leaves its console, not All games.
    open(&mut ui, "Game Boy Advance");
    let racer = find(&ui, "Racer");
    ui.press(Key::V);
    let puzzle = find(&ui, "Puzzle");
    let card = settled_rect(&mut ui, size, puzzle).center();
    menu(&mut ui, card);
    let name = ui.app.lib.games[ui.app.visible[ui.app.cursor.pos]]
        .name
        .clone();
    assert_eq!(name, "Puzzle");
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let customize = open_submenu(&mut ui, size, &frame, "Customize");
    let pages = open_submenu(&mut ui, size, &customize, "Move to page");
    ui.click(size, text_positions(&pages, "Steam Deck")[0].center());
    wait(&mut ui);
    assert!(!Popup::is_any_open(&ctx));
    assert_eq!(names(&ui), ["Racer"]);
    assert_eq!(ui.app.page_counts, [1]);
    open(&mut ui, "All games");
    assert_eq!(names(&ui), ["Puzzle", "Racer"]);

    // A page made for a game takes it along. Programs stay out of All games.
    let discord = find(&ui, "Discord");
    ui.app.page_dialog = Some(pages::PageDialog::new_page(Some(discord)));
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![Event::Text("Apps".into())]);
    ui.press(Key::Enter);
    wait(&mut ui);
    assert_eq!(ui.app.scope, Scope::default());
    assert_eq!(page_names(&ui), ["Apps", "Steam Deck"]);
    assert_eq!(ui.app.page_counts, [1, 1]);
    assert_eq!(names(&ui), ["Puzzle", "Racer"]);
    assert!(!ui.app.counts.contains_key("Programs"));

    // The keyboard steps through pages before the consoles.
    open(&mut ui, "All games");
    for tab in ["Apps", "Steam Deck", "Game Boy Advance"] {
        ui.press(Key::E);
        assert_eq!(ui.app.scope.view(), tab);
    }

    // Renaming from the platform tile's menu keeps its games, its layout and it open.
    open(&mut ui, "Steam Deck");
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);
    let tab = platform_tile(&mut ui, "Steam Deck");
    menu(&mut ui, tab);
    click(&mut ui, "Edit page…");
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![Event::Text("!".into())]);
    click(&mut ui, "Save");
    wait(&mut ui);
    assert_eq!(ui.app.scope.view(), "Steam Deck!");
    assert_eq!(names(&ui), ["Puzzle"]);
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);

    // Opened with Enter, the dialog replaces the menu and waits for a new name.
    open(&mut ui, "Apps");
    let tab = platform_tile(&mut ui, "Apps");
    menu(&mut ui, tab);
    let item = shown(&mut ui, "Edit page…").unwrap().center();
    // The item itself, not the menu around it or the bar tile below it.
    let focused = |ui: &mut Preview| {
        ui.frame_at(size, vec![key(Key::Tab, true, Modifiers::NONE)]);
        let id = ctx.memory(|m| m.focused());
        id.and_then(|id| ctx.read_response(id)).is_some_and(|r| {
            r.layer_id.order == Order::Foreground && r.rect.height() < 40. && r.rect.contains(item)
        })
    };
    assert!((0..60).any(|_| focused(&mut ui)));
    ui.frame_at(size, vec![key(Key::Enter, true, Modifiers::NONE)]);
    assert!(ui.app.page_dialog.is_some() && ui.app.scan.is_none());
    assert!(!Popup::is_any_open(&ctx));
    // Nor is a space that won't be saved a new name.
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![Event::Text(" ".into())]);
    assert!(matches!(
        &ui.app.page_dialog,
        Some(pages::PageDialog::Edit { page, .. }) if page.name == "Apps "
    ));
    ui.press(Key::Enter);
    assert!(ui.app.page_dialog.is_some() && ui.app.scan.is_none());

    // Tab goes from the name to the icons, where Enter picks one.
    let icon = |ui: &mut Preview, id: &str| {
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        image_positions(&frame, ui.app.page_icons[id].texture.id())
            .last()
            .unwrap()
            .center()
    };
    let star = icon(&mut ui, "star");
    let focused = |ui: &mut Preview| {
        ui.frame_at(size, vec![key(Key::Tab, true, Modifiers::NONE)]);
        let id = ctx.memory(|m| m.focused());
        id.and_then(|id| ctx.read_response(id))
            .is_some_and(|r| r.rect.height() < 40. && r.rect.contains(star))
    };
    assert!((0..20).any(|_| focused(&mut ui)));
    ui.frame_at(size, vec![key(Key::Enter, true, Modifiers::NONE)]);
    assert!(ui.app.page_dialog.is_some() && ui.app.scan.is_none());
    click(&mut ui, "Save");
    wait(&mut ui);
    assert_eq!(ui.app.lib.pages[0].icon, "star");
    assert_eq!(page_names(&ui), ["Apps", "Steam Deck!"]);
    assert_eq!(ui.app.platform_icon("Apps"), Some("star"));

    // Sort and order move with a renamed page, and the layout stays across restart.
    ui.app.toggle_layout();
    ui.app.view_saver = None;
    open(&mut ui, "All games");
    for _ in 0..20 {
        ui.app.toggle_layout();
    }
    open(&mut ui, "Steam Deck!");
    ui.app.toggle_layout();
    ui.app.set_sort(store::ViewSort::Source);
    let puzzle_key = library::key(&ui.app.lib.games[puzzle].path);
    let order = vec![puzzle_key];
    ui.app.set_order(&ctx, "Steam Deck!".into(), order.clone());
    wait(&mut ui);
    let old = ui.app.lib.pages[1].clone();
    ui.app.page_dialog = Some(pages::PageDialog::Edit {
        page: store::Page {
            name: "Handheld".into(),
            ..old.clone()
        },
        old: Some(old),
        game: None,
    });
    ui.frame(vec![]);
    ui.press(Key::Enter);
    wait(&mut ui);
    assert_eq!(ui.app.scope.view(), "Handheld");
    assert_eq!(ui.app.sort(), store::ViewSort::Source);
    assert_eq!(ui.app.lib.view_orders["Handheld"], order);

    // A restart keeps the pages. Removing one sends its games back.
    ui.app.view_saver = None;
    let mut ui = Preview::isolated(root.clone());
    ui.app.run(&ctx, Change::Refresh);
    wait(&mut ui);
    assert_eq!(ui.app.lib.pages[0].icon, "star");
    open(&mut ui, "Handheld");
    assert_eq!(names(&ui), ["Puzzle"]);
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);
    assert_eq!(ui.app.sort(), store::ViewSort::Source);
    assert_eq!(ui.app.lib.view_orders["Handheld"], order);
    let tab = platform_tile(&mut ui, "Handheld");
    menu(&mut ui, tab);
    click(&mut ui, "Remove page…");
    click(&mut ui, "Remove page");
    wait(&mut ui);
    assert_eq!(ui.app.scope, Scope::default());
    assert_eq!(page_names(&ui), ["Apps"]);
    open(&mut ui, "Game Boy Advance");
    assert_eq!(names(&ui), ["Puzzle", "Racer"]);
    assert!(ui.app.lib.games[racer].edits.page.is_none());
}

#[test]
fn several_games_are_selected_removed_and_unhidden_together() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let mut ui = Preview::isolated(root.clone());
    fs::create_dir(root.path().join("roms")).unwrap();
    let file = |name: &str| {
        let path = root.path().join(name);
        fs::write(&path, []).unwrap();
        path
    };
    let location = ui.app.location.clone();
    let save = |change| location.run(change, None).unwrap();
    save(Change::Emulator("mgba".into(), Some(file("mGBA.exe"))));
    // Apex is added by itself and is also in a scanned folder.
    let both = file("roms/Apex.gba");
    for name in ["Bolt", "Comet", "Drift"] {
        file(&format!("roms/{name}.gba"));
    }
    let solo = file("Echo.gba");
    save(Change::AddPaths(vec![both, solo.clone()]));
    save(Change::AddFolder("mgba".into(), root.path().join("roms")));
    save(Change::AddPrograms(vec![file("Flint.exe")], true));

    let size = vec2(1180., 760.);
    let settle = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame_at(size, vec![]);
        }
    };
    let names = |ui: &Preview, ticked: bool| -> Vec<_> {
        let games = ui.app.visible.iter();
        let picked = ui.app.selection.as_ref().map(|s| &s.ticked);
        games
            .filter(|i| !ticked || picked.unwrap().contains(i))
            .map(|&i| ui.app.lib.games[i].name.clone())
            .collect()
    };
    let label = |ui: &mut Preview, text: &str| {
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        text_positions(&frame, text).last().copied()
    };
    let choose = |ui: &mut Preview, text: &str| {
        let at = if text == "View options" {
            ui.frame_at(size, vec![]);
            ui.frame_at(size, vec![]);
            options_button(ui, size).center()
        } else {
            label(ui, text).expect(text).center()
        };
        ui.click(size, at);
    };
    // Clicks a card's cover with keys held.
    let card = |ui: &mut Preview, name: &str, modifiers: Modifiers| {
        let at = label(ui, name).expect(name).left_top() + vec2(20., -60.);
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        };
        for event in [Event::PointerMoved(at), button(true), button(false)] {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events: vec![event],
                modifiers,
                ..Default::default()
            };
            ui.app.read_controls(&ui.ctx, &mut raw);
            let _ = ui.ctx.run(raw, |ctx| ui.app.draw(ctx));
        }
    };
    let ctx = ui.ctx.clone();
    ui.app.run(&ctx, Change::Refresh);
    settle(&mut ui);
    let all = ["Apex", "Bolt", "Comet", "Drift", "Echo", "Flint"];
    assert_eq!(names(&ui, false), all);

    // Select ticks games instead of playing them, and nothing else moves.
    let before = label(&mut ui, "Comet");
    choose(&mut ui, "View options");
    choose(&mut ui, "Select games");
    assert_eq!(label(&mut ui, "Comet"), before);
    card(&mut ui, "Bolt", Modifiers::NONE);
    assert_eq!(names(&ui, true), ["Bolt"]);
    card(&mut ui, "Bolt", Modifiers::NONE);
    assert!(names(&ui, true).is_empty());
    assert!(ui.app.confirm.is_none() && ui.app.starting.is_none());
    // Nothing is ticked, so there is nothing to remove.
    choose(&mut ui, "Remove…");
    assert!(!ui.app.selection.as_ref().unwrap().confirm);
    choose(&mut ui, "Cancel");
    assert!(ui.app.selection.is_none());

    // Ctrl starts selecting by itself. Shift goes from the last one, either way.
    card(&mut ui, "Drift", Modifiers::CTRL);
    card(&mut ui, "Bolt", Modifiers::SHIFT);
    assert_eq!(names(&ui, true), ["Bolt", "Comet", "Drift"]);
    // A game that a search leaves out is no longer ticked.
    ui.app.query = "t".into();
    ui.app.filter_games();
    ui.app.query.clear();
    ui.app.filter_games();
    assert_eq!(names(&ui, true), ["Bolt", "Comet", "Drift"]);
    ui.app.query = "o".into();
    ui.app.filter_games();
    ui.app.query.clear();
    ui.app.filter_games();
    assert_eq!(names(&ui, true), ["Bolt", "Comet"]);

    // Enter ticks, Escape stops, and games can't be arranged meanwhile.
    ui.app.set_sort(store::ViewSort::Own);
    assert!(!ui.app.can_arrange());
    ui.press(Key::Home);
    ui.press(Key::Enter);
    assert_eq!(names(&ui, true), ["Apex", "Bolt", "Comet"]);
    // Details and Favorite wait, as the hints say.
    ui.press(Key::I);
    ui.press(Key::F);
    assert!(ui.app.details.is_none() && ui.app.scan.is_none());
    assert_eq!(names(&ui, true), ["Apex", "Bolt", "Comet"]);
    ui.press(Key::Escape);
    assert!(ui.app.selection.is_none() && ui.app.can_arrange());
    ui.app.set_sort(store::ViewSort::Name);

    // Carousel disables Select games, and switching to it stops selecting.
    card(&mut ui, "Echo", Modifiers::CTRL);
    ui.press(Key::V);
    assert!(ui.app.selection.is_none());
    choose(&mut ui, "View options");
    choose(&mut ui, "Select games");
    assert!(ui.app.selection.is_none());
    ui.press(Key::Escape);
    ui.press(Key::V);
    ui.app.cursor.area = Area::Mouse;

    // Only games that scans find are hidden, without a scan.
    card(&mut ui, "Bolt", Modifiers::CTRL);
    choose(&mut ui, "Remove…");
    assert!(label(&mut ui, "Remove 1 game?").is_some());
    ui.press(Key::Escape);
    assert!(!ui.app.selection.as_ref().unwrap().confirm);
    assert_eq!(names(&ui, true), ["Bolt"]);
    // A failed save keeps the ticks, to try again.
    let (tx, rx) = mpsc::channel();
    tx.send(Err("disk full".into())).unwrap();
    ui.app.scan = Some(rx);
    ui.frame_at(size, vec![]);
    assert!(ui.app.toasts.take_problem().is_some());
    assert_eq!(names(&ui, true), ["Bolt"]);
    choose(&mut ui, "Remove…");
    choose(&mut ui, "Remove");
    settle(&mut ui);
    assert!(ui.app.selection.is_none());
    assert_eq!(
        names(&ui, false),
        ["Apex", "Comet", "Drift", "Echo", "Flint"]
    );

    // Added files leave the library. One that a folder also has is hidden.
    choose(&mut ui, "View options");
    choose(&mut ui, "Select games");
    choose(&mut ui, "Select all");
    assert_eq!(names(&ui, true).len(), 5);
    choose(&mut ui, "Remove…");
    assert!(label(&mut ui, "Remove 5 games?").is_some());
    assert!(label(&mut ui, "3 you added will leave the library.").is_some());
    choose(&mut ui, "Remove");
    settle(&mut ui);
    assert!(
        ui.app.toasts.problem().is_none(),
        "{:?}",
        ui.app.toasts.problem()
    );
    assert!(ui.app.visible.is_empty() && ui.app.selection.is_none());
    assert!(ui.app.lib.sources.files.is_empty() && ui.app.lib.sources.programs.is_empty());
    assert!(solo.is_file());

    // Hidden brings them back together, also after a restart.
    let mut ui = Preview::isolated(root.clone());
    ui.app.run(&ctx, Change::Refresh);
    settle(&mut ui);
    ui.app.open(Scope::Category(Category::Hidden));
    assert_eq!(names(&ui, false), ["Apex", "Bolt", "Comet", "Drift"]);
    card(&mut ui, "Apex", Modifiers::CTRL);
    card(&mut ui, "Comet", Modifiers::SHIFT);
    assert!(label(&mut ui, "Remove…").is_none());
    choose(&mut ui, "Unhide");
    settle(&mut ui);
    assert_eq!(names(&ui, false), ["Drift"]);
    ui.app.open(Scope::default());
    assert_eq!(names(&ui, false), ["Apex", "Bolt", "Comet"]);
}

#[test]
fn all_games_header_names_the_selected_games_platform_only_in_the_carousel() {
    let mut ui = Preview::new();
    ui.app.open(Scope::default());
    assert_eq!(ui.app.layout(), store::ViewLayout::Grid);
    for pos in 0..ui.app.visible.len() {
        ui.app.cursor.pos = pos;
        let (name, mark) = ui.app.platform_title();
        assert!(name == "All games" && mark.is_none(), "{name}");
    }
    ui.app.set_layout(store::ViewLayout::Carousel);
    let systems: Vec<_> = ui
        .app
        .visible
        .iter()
        .map(|&index| ui.app.lib.games[index].system)
        .collect();
    let other = systems.iter().position(|&s| s != systems[0]).unwrap();
    for pos in [0, other] {
        ui.app.cursor.pos = pos;
        let all = ui.app.platform_title().0;
        ui.app.scope = Scope::Platform(catalog::system_name(systems[pos]).into());
        assert_eq!(all, ui.app.platform_title().0);
        ui.app.scope = Scope::default();
    }
}

#[test]
fn platform_names_fit_in_the_header() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let header_bounds = Rect::from_min_size(Pos2::ZERO, vec2(size.x, header::HEADER_HEIGHT));
    let scopes = Category::ALL
        .into_iter()
        .map(Scope::Category)
        .chain(catalog::system_names().map(|name| Scope::Platform(name.into())));
    for scope in scopes {
        ui.app.scope = scope;
        let (expected, mark) = ui.app.platform_title();
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        if matches!(mark, Some(bar::Mark::Platform(_))) {
            let logo = ui
                .ctx
                .read_response(Id::new("platform title"))
                .unwrap_or_else(|| panic!("missing header logo for {expected}"))
                .rect;
            assert!(
                header_bounds.contains_rect(logo),
                "{expected}: {logo:?} outside {header_bounds:?}"
            );
        } else {
            let title = frame
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    Shape::Text(text)
                        if text.galley.text() == expected && text.pos.y < header::HEADER_HEIGHT =>
                    {
                        Some(text)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing header title {expected}"));
            assert!(!title.galley.elided, "{expected}");
        }
    }
}

#[test]
fn an_accent_colors_the_app_and_is_there_from_the_first_frame() {
    let mut ui = Preview::new();
    let brand = colors();
    ui.app.settings = Some(SettingsTab::Appearance);
    // All chips fit the smallest window.
    let size = vec2(800., 540.);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    for name in theme::PRESETS.iter().map(|p| p.0).chain(["Custom"]) {
        let chip = text_positions(&frame, name)[0];
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(chip));
    }
    // Custom is a chip like the rest, and opens the picker.
    ui.click(size, text_positions(&frame, "Custom")[0].center());
    ui.frame_at(size, vec![]);
    assert!(Popup::is_any_open(&ui.ctx));
    ui.press(Key::Escape);
    ui.frame_at(size, vec![]);
    ui.click(size, text_positions(&frame, "Ember")[0].center());
    let ember = colors();
    assert_ne!(ember, brand);
    assert_eq!(ui.ctx.style().visuals.window_fill, ember.panel);

    // Dragging a custom color shows it, but saves it once, on release.
    let custom = [200, 30, 90];
    let held = |pressed| Event::PointerButton {
        pos: pos2(1., 1.),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    ui.frame_at(size, vec![held(true)]);
    ui.app.accent = custom;
    ui.frame_at(size, vec![]);
    assert_ne!(ui.app.saved_accent, custom);
    ui.frame_at(size, vec![held(false)]);
    assert_eq!(ui.app.saved_accent, custom);

    // Dropping the saver waits for it, as closing the window does.
    ui.app.view_saver = None;
    let Preview { app, .. } = ui;
    let location = app.location.clone();
    let store::Location::Temporary(root) = &location else {
        unreachable!()
    };
    assert_eq!(store::saved_accent(&location), custom);
    theme::apply(&Context::default(), store::NAVY, store::Appearance::Dark);
    let restarted = Preview::isolated(root.clone());
    assert_eq!(restarted.app.accent, custom);
    assert_ne!(colors(), brand);
}

#[test]
fn opening_settings_and_returning_preserves_filter_layout_and_scroll() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    ui.frame_at(size, vec![]);
    let grid_point = pos2(600., 360.);
    ui.frame_at(size, vec![Event::PointerMoved(grid_point)]);
    for _ in 0..8 {
        ui.frame_at(
            size,
            vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -80.),
                modifiers: Modifiers::NONE,
            }],
        );
    }
    // Let smooth wheel scrolling finish before reading the baseline offset.
    for _ in 0..30 {
        ui.frame_at(size, vec![]);
    }
    let saved_offset = ui.app.cursor.offset();
    assert!(saved_offset > 200., "{saved_offset}");
    let saved_layout = ui.app.layout();

    let open_settings = |ui: &mut Preview| {
        ui.frame_at(size, vec![]);
        let tile = ui.bar_tile("Settings").unwrap();
        ui.click(size, tile.center());
        assert_eq!(ui.app.settings, Some(SettingsTab::General));
    };

    // Back button returns to the exact same scope, layout and scroll offset.
    open_settings(&mut ui);
    let frame = ui.frame_at(size, vec![]);
    let back = text_positions(&frame, "Back")[0];
    ui.click(size, back.center());
    assert!(ui.app.settings.is_none());
    ui.frame_at(size, vec![]);
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    assert_eq!(ui.app.layout(), saved_layout);
    assert!(
        (ui.app.cursor.offset() - saved_offset).abs() < 1.,
        "got {}, expected {saved_offset}",
        ui.app.cursor.offset()
    );

    // Escape also returns to the exact same state.
    open_settings(&mut ui);
    ui.press(Key::Escape);
    assert!(ui.app.settings.is_none());
    ui.frame_at(size, vec![]);
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    assert_eq!(ui.app.layout(), saved_layout);
    assert!(
        (ui.app.cursor.offset() - saved_offset).abs() < 1.,
        "got {}, expected {saved_offset}",
        ui.app.cursor.offset()
    );
}

#[test]
fn settings_bar_tile_sits_at_the_right_without_shifting_bar() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let labels = ["All", "Favorites", "Hidden", "Scan again", "Settings"];
    let bar_tiles = |ui: &Preview| labels.map(|label| ui.bar_tile(label).expect(label));

    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    // Icons alone: the names are in the tooltips.
    for label in labels {
        assert!(text_positions(&frame, label).is_empty(), "{label}");
    }
    let before = bar_tiles(&ui);
    let [all, favorites, hidden, scan_again, settings] = before;
    assert!(all.right() < favorites.left() && favorites.right() < hidden.left());
    assert!(hidden.right() < scan_again.left() && scan_again.right() < settings.left());

    ui.click(size, settings.center());
    assert_eq!(ui.app.settings, Some(SettingsTab::General));
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    for label in labels {
        assert!(ui.bar_tile(label).is_none(), "{label} shows in Settings");
    }

    ui.press(Key::Escape);
    assert!(ui.app.settings.is_none());
    ui.frame_at(size, vec![]);
    let after = bar_tiles(&ui);
    for (before, after) in before.into_iter().zip(after) {
        assert!((before.center().x - after.center().x).abs() <= 1.5);
        assert_eq!(before.bottom(), after.bottom());
    }
}

#[test]
fn settings_categories_fit_horizontally_at_minimum_window() {
    let mut ui = Preview::new();
    ui.app.lib.issues.push(
        "A folder with a very long path could not be scanned and should wrap cleanly.".into(),
    );
    ui.app.lib.sources.folders.push(library::Folder {
        emulator: "mgba".into(),
        path: PathBuf::from(r"C:\Games\Very\Long\Nested\Collection\GameBoyAdvance"),
        recursive: false,
        removed: vec![],
    });
    ui.app
        .lib
        .sources
        .files
        .push(PathBuf::from(r"C:\Games\Single\Adventure.gba"));
    let app_path = PathBuf::from(r"C:\Tools\Launcher\App.exe");
    ui.app.lib.sources.programs.push(library::SavedProgram {
        path: app_path.clone(),
        game: false,
        program: Arc::new(library::Program {
            target: app_path,
            arguments: String::new(),
            start_in: None,
        }),
    });
    ui.app
        .lib
        .sources
        .executables
        .insert("mgba".into(), PathBuf::from(r"C:\Emulators\mGBA\mGBA.exe"));
    let size = vec2(800., 540.);
    for tab in SettingsTab::ALL {
        ui.app.settings = Some(tab);
        ui.frame_at(size, vec![]);
        let frame = ui.frame_at(size, vec![]);
        let content_texts: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|item| {
                let Shape::Text(text) = &item.shape else {
                    return None;
                };
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                (rect.top() >= header::HEADER_HEIGHT && rect.bottom() <= size.y - bar::BAR_HEIGHT)
                    .then_some((text.galley.text().to_owned(), rect))
            })
            .collect();
        assert!(!content_texts.is_empty(), "{tab:?}");
        for (label, rect) in content_texts {
            assert!(
                rect.left() >= 0. && rect.right() <= size.x,
                "{tab:?}: {label:?} clipped at {rect:?}"
            );
        }
    }
}

#[test]
fn context_menu_shows_admin_only_for_programs_and_disables_folder_for_store_apps() {
    let root = Arc::new(tempfile::tempdir().unwrap());
    let path = root.path();
    let app = path.join("MyTool.exe");
    fs::write(&app, []).unwrap();
    let explorer = path.join("explorer.exe");
    fs::write(&explorer, []).unwrap();
    let stores = library::Stores {
        microsoft: Some((
            explorer,
            vec![crate::microsoft::Game {
                name: "Store Game".into(),
                app: "Microsoft.Example_8wekyb3d8bbwe!App".into(),
                icon: None,
                store_id: None,
            }],
        )),
        ..Default::default()
    };
    let mut ui = Preview::isolated(root.clone());
    ui.app
        .location
        .run(Change::AddPrograms(vec![app.clone()], true), None)
        .unwrap();
    let mut db =
        store::Store::open(&ui.app.location.root().unwrap().join("library.sqlite3")).unwrap();
    let lib = library::collect_with_stores(path, Some(&mut db), vec![], vec![], stores);
    drop(db);
    let (tx, rx) = mpsc::channel();
    tx.send(Ok((Update::Scanned(Box::new(lib)), None))).unwrap();
    ui.app.scan = Some(rx);
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);

    let open_menu = |ui: &mut Preview, title: &str| {
        let frame = ui.frame_at(size, vec![]);
        let pos = text_positions(&frame, title)[0].center();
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
        ui.frame_at(size, vec![])
    };

    // Added program, filed as a PC game: Play, Details and Show in folder
    // first; Launch as administrator under Manage.
    let menu = open_menu(&mut ui, "MyTool");
    let launch = text_positions(&menu, "Play")[0];
    let details = text_positions(&menu, "Details…")[0];
    let folder = text_positions(&menu, "Show in folder")[0];
    assert!(launch.top() < details.top() && details.top() < folder.top());
    let manage = open_submenu(&mut ui, size, &menu, "Manage");
    assert!(!text_positions(&manage, "Launch as administrator").is_empty());
    ui.press(Key::Escape);
    ui.press(Key::Escape);

    // Microsoft Store game: Windows hides its files, so no Show in folder,
    // and no Launch as administrator.
    let menu = open_menu(&mut ui, "Store Game");
    assert!(text_positions(&menu, "Show in folder").is_empty());
    if !text_positions(&menu, "Manage").is_empty() {
        let manage = open_submenu(&mut ui, size, &menu, "Manage");
        assert!(text_positions(&manage, "Launch as administrator").is_empty());
    }
    ui.press(Key::Escape);
    ui.press(Key::Escape);

    // A missing program is reported before any shell call.
    fs::remove_file(&app).unwrap();
    let prog_index = ui
        .app
        .lib
        .games
        .iter()
        .position(|g| g.name == "MyTool")
        .unwrap();
    let ctx = ui.ctx.clone();
    ui.app.show_in_folder(&ctx, prog_index);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.toasts.problem().is_none() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    let notice = ui.app.toasts.take_problem().unwrap();
    assert!(
        notice.contains("MyTool isn't at") && notice.contains("anymore."),
        "{notice}"
    );

    ui.app.run_as_admin(&ctx, prog_index);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.toasts.problem().is_none() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    let notice = ui.app.toasts.take_problem().unwrap();
    assert!(
        notice.contains("MyTool isn't at") && notice.contains("anymore."),
        "{notice}"
    );
}

#[test]
fn cover_picker_keeps_fixed_size_across_states_and_saves_clicked_cover() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let game_path = ui.app.lib.games[0].saved_as();
    let title = ui.app.lib.games[0].name.clone();
    let (tx, rx) = mpsc::channel();
    ui.app.cover_picker = Some(covers::CoverPicker::with_receiver(
        0,
        game_path.clone(),
        title.clone(),
        rx,
    ));
    ui.frame_at(size, vec![]);
    let loading = ui.frame_at(size, vec![]);
    assert!(!text_positions(&loading, "Looking for covers…").is_empty());
    let cancel_loading = text_positions(&loading, "Cancel")[0];

    // Failure state keeps the same Cancel button position and shows Retry.
    tx.send(Err("Artwork request timed out.".into())).unwrap();
    ui.frame_at(size, vec![]);
    let failed = ui.frame_at(size, vec![]);
    assert!(!text_positions(&failed, "Artwork request timed out.").is_empty());
    assert!(!text_positions(&failed, "Retry").is_empty());
    let cancel_failed = text_positions(&failed, "Cancel")[0];
    assert_eq!(cancel_failed, cancel_loading);

    // Empty state keeps the same Cancel button position.
    let (tx, rx) = mpsc::channel();
    ui.app.cover_picker = Some(covers::CoverPicker::with_receiver(
        0,
        game_path.clone(),
        title.clone(),
        rx,
    ));
    tx.send(Ok(vec![])).unwrap();
    ui.frame_at(size, vec![]);
    let empty = ui.frame_at(size, vec![]);
    assert!(!text_positions(&empty, "No covers found online for this game.").is_empty());
    assert_eq!(text_positions(&empty, "Cancel")[0], cancel_loading);

    // Escape closes the picker.
    ui.press(Key::Escape);
    assert!(ui.app.cover_picker.is_none());

    // Results state keeps the same Cancel button position and saves a clicked cover.
    let sample = include_bytes!("../../../src/assets/branding/Addedami-Pearl.png");
    let png = crate::art::normalized(sample, false).unwrap();
    let img = crate::art::decode_bounded(&png, [240, 360]).unwrap();
    let (tx, rx) = mpsc::channel();
    ui.app.cover_picker = Some(covers::CoverPicker::with_receiver(
        0,
        game_path.clone(),
        title,
        rx,
    ));
    tx.send(Ok(vec![(png.clone(), img)])).unwrap();
    ui.frame_at(size, vec![]);
    let ready = ui.frame_at(size, vec![]);
    assert_eq!(text_positions(&ready, "Cancel")[0], cancel_loading);
    let heading = text_positions(&ready, "Choose cover")[0];
    let first_tile = pos2(heading.left() + 60., heading.bottom() + 90.);
    ui.click(size, first_tile);
    assert!(ui.app.cover_picker.is_none());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame_at(size, vec![]);
    }
    let db =
        store::Store::reader(&ui.app.location.root().unwrap().join("library.sqlite3")).unwrap();
    assert_eq!(db.cover(&game_path), Some(png));
}

#[test]
fn settings_shows_missing_sources_with_locate_and_caches_sign_in_state() {
    let mut ui = Preview::new();
    let missing_rom = PathBuf::from(r"C:\Missing\Lost.gba");
    let missing_exe = PathBuf::from(r"C:\Missing\Lost.exe");
    ui.app.lib.sources.files.push(missing_rom.clone());
    ui.app.lib.missing.insert(library::key(&missing_rom));
    ui.app.lib.sources.programs.push(library::SavedProgram {
        path: missing_exe.clone(),
        game: false,
        program: Arc::new(library::Program {
            target: missing_exe.clone(),
            arguments: String::new(),
            start_in: None,
        }),
    });
    ui.app.lib.missing.insert(library::key(&missing_exe));

    let size = vec2(1180., 760.);
    ui.app.settings = Some(SettingsTab::Library);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    // Both sections auto-open and display Locate… and Missing.
    assert_eq!(text_positions(&frame, "Locate…").len(), 2);
    assert_eq!(text_positions(&frame, "Missing").len(), 2);

    // General tab shows the sign-in checkbox and caches the startup state until Settings closes.
    ui.app.settings = Some(SettingsTab::General);
    assert!(ui.app.open_at_sign_in.is_none());
    ui.frame_at(size, vec![]);
    let general = ui.frame_at(size, vec![]);
    assert!(!text_positions(&general, "Open Addedami when you sign in to Windows").is_empty());
    assert!(ui.app.open_at_sign_in.is_some());
    ui.app.settings = None;
    ui.frame_at(size, vec![]);
    assert!(ui.app.open_at_sign_in.is_none());
}

#[test]
fn opening_a_destination_replaces_the_previous_one() {
    let mut ui = Preview::new();
    let snes = ui
        .app
        .lib
        .games
        .iter()
        .position(|g| g.system == "snes")
        .unwrap();
    let gba = ui
        .app
        .lib
        .games
        .iter()
        .position(|g| g.system == "gba")
        .unwrap();
    ui.app.lib.games[snes].favorite = true;
    ui.app.lib.games[gba].favorite = true;

    ui.app.open(Scope::Category(Category::Favorites));
    assert_eq!(ui.app.scope, Scope::Category(Category::Favorites));
    assert_eq!(ui.app.scope.platform(), None);
    assert_eq!(ui.app.visible.len(), 2);

    ui.app.open(Scope::Platform("Super Nintendo".into()));
    assert_eq!(ui.app.scope, Scope::Platform("Super Nintendo".into()));
    assert_eq!(ui.app.scope.platform(), Some("Super Nintendo"));
    assert_eq!(ui.app.visible, [snes]);

    ui.app.open(Scope::default());
    assert_eq!(ui.app.scope, Scope::Category(Category::All));
    assert_eq!(ui.app.scope.platform(), None);
    assert_eq!(ui.app.visible.len(), 41);

    ui.app.open(Scope::Category(Category::Hidden));
    assert_eq!(ui.app.scope, Scope::Category(Category::Hidden));
    assert_eq!(ui.app.scope.platform(), None);
    assert!(ui.app.visible.is_empty());

    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    assert_eq!(ui.app.scope, Scope::Platform("Game Boy Advance".into()));
    assert_eq!(ui.app.scope.platform(), Some("Game Boy Advance"));
    assert_eq!(ui.app.visible.len(), 40);
}

#[test]
fn returning_to_a_platform_restores_its_selected_game() {
    let mut ui = Preview::new();
    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    ui.press(Key::Home);
    for _ in 0..3 {
        ui.press(Key::ArrowRight);
    }
    assert_eq!(ui.app.cursor.pos, 3);
    let remembered = ui.app.visible[3];

    ui.app.open(Scope::Platform("Super Nintendo".into()));
    assert_eq!(ui.app.cursor.pos, 0);

    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    assert_eq!(ui.app.cursor.pos, 3);
    assert_eq!(ui.app.visible[ui.app.cursor.pos], remembered);
}

#[test]
fn view_options_shows_game_actions_only_when_a_game_is_selected() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);

    // Right-clicking empty library space shows only Library and view options.
    ui.app.open(Scope::Platform("Super Nintendo".into()));
    ui.frame_at(size, vec![]);
    let empty = pos2(size.x - 100., size.y - bar::BAR_HEIGHT - 60.);
    ui.frame_at(size, vec![Event::PointerMoved(empty)]);
    for pressed in [true, false] {
        ui.frame_at(
            size,
            vec![Event::PointerButton {
                pos: empty,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    assert!(!text_positions(&menu, "Switch to Carousel").is_empty());
    assert!(text_positions(&menu, "Play").is_empty());
    assert!(text_positions(&menu, "Details…").is_empty());
    ui.press(Key::Escape);

    // With no visible games, opening View options lists only library items.
    ui.app.open(Scope::Category(Category::Favorites));
    assert!(ui.app.visible.is_empty());
    ui.app.open_menu = true;
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    assert!(!text_positions(&menu, "Switch to Carousel").is_empty());
    assert!(text_positions(&menu, "Play").is_empty());
    assert!(text_positions(&menu, "Details…").is_empty());
    ui.press(Key::Escape);

    // With a game visible, Menu opens the selected game's menu, with the
    // library's a row further down; the header button opens the library's.
    ui.app.open(Scope::default());
    assert!(!ui.app.visible.is_empty());
    ui.app.open_menu = true;
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    assert!(!text_positions(&menu, "Play").is_empty());
    assert!(!text_positions(&menu, "Details…").is_empty());
    assert!(!text_positions(&menu, "Library and view").is_empty());
    assert!(text_positions(&menu, "Switch to Carousel").is_empty());
    ui.press(Key::Escape);
    let menu = library_menu(&mut ui, size);
    assert!(text_positions(&menu, "Play").is_empty());
    assert!(!text_positions(&menu, "Switch to Carousel").is_empty());
    ui.press(Key::Escape);
}

#[test]
fn bottom_bar_switches_categories_and_platforms_and_keeps_settings_anchored() {
    let mut ui = Preview::new();
    let size = vec2(1280., 720.);

    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    ui.click(size, ui.bar_tile("Favorites").unwrap().center());
    assert_eq!(ui.app.scope, Scope::Category(Category::Favorites));

    ui.frame_at(size, vec![]);
    ui.click(size, ui.bar_tile("Hidden").unwrap().center());
    assert_eq!(ui.app.scope, Scope::Category(Category::Hidden));

    let gba_index = ui
        .app
        .platforms
        .iter()
        .position(|p| p == "Game Boy Advance")
        .unwrap();
    let gba = settled_platform_rect(&mut ui, size, gba_index);
    ui.click(size, gba.center());
    assert_eq!(ui.app.scope, Scope::Platform("Game Boy Advance".into()));

    for size in [vec2(1280., 720.), vec2(1920., 1080.)] {
        let mut expected = None;
        for scope in [
            Scope::default(),
            Scope::Platform("Game Boy Advance".into()),
            Scope::Platform("Super Nintendo".into()),
        ] {
            ui.app.open(scope.clone());
            ui.frame_at(size, vec![]);
            ui.frame_at(size, vec![]);
            let settings = ui.bar_tile("Settings").unwrap();
            let distance = size.x - settings.right();
            match expected {
                None => expected = Some(distance),
                Some(expected) => assert!(
                    (distance - expected).abs() < 0.5,
                    "{size:?} {scope:?}: {distance} vs {expected}"
                ),
            }
        }
    }
}

#[test]
fn navigation_destinations_filter_games_and_opening_a_platform_leaves_category() {
    let mut ui = Preview::new();
    let snes = ui
        .app
        .lib
        .games
        .iter()
        .position(|g| g.system == "snes")
        .unwrap();
    let gba_fav = ui
        .app
        .lib
        .games
        .iter()
        .position(|g| g.system == "gba")
        .unwrap();
    let gba_hidden = ui
        .app
        .lib
        .games
        .iter()
        .rposition(|g| g.system == "gba")
        .unwrap();
    ui.app.lib.games[snes].favorite = true;
    ui.app.lib.games[gba_fav].favorite = true;
    ui.app.lib.games[gba_hidden].hidden = true;
    ui.app.lib.games[gba_hidden].favorite = true;

    ui.app.open(Scope::default());
    assert_eq!(ui.app.visible.len(), 40);
    assert!(ui.app.visible.contains(&snes));
    assert!(ui.app.visible.contains(&gba_fav));
    assert!(!ui.app.visible.contains(&gba_hidden));

    ui.app.open(Scope::Category(Category::Favorites));
    assert_eq!(ui.app.visible.len(), 2);
    assert!(ui.app.visible.contains(&snes));
    assert!(ui.app.visible.contains(&gba_fav));
    assert!(!ui.app.visible.contains(&gba_hidden));

    ui.app.open(Scope::Category(Category::Hidden));
    assert_eq!(ui.app.visible, [gba_hidden]);

    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    assert_eq!(ui.app.scope, Scope::Platform("Game Boy Advance".into()));
    assert_eq!(ui.app.visible.len(), 39);
    assert!(!ui.app.visible.contains(&snes));
    assert!(!ui.app.visible.contains(&gba_hidden));
}

#[test]
fn platform_puts_favorites_first_and_keeps_a_favorited_game_selected() {
    let mut ui = Preview::new();
    let find = |ui: &Preview, name: &str| {
        ui.app
            .lib
            .games
            .iter()
            .position(|g| g.name == name)
            .unwrap()
    };
    let g10 = find(&ui, "Game 10");
    let g15 = find(&ui, "Game 15");
    let g25 = find(&ui, "Game 25");
    ui.app.lib.games[g10].favorite = true;
    ui.app.lib.games[g25].favorite = true;

    ui.app.open(Scope::default());
    assert_eq!(ui.app.lib.games[ui.app.visible[0]].name, "Final");

    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    assert_eq!(&ui.app.visible[..2], &[g10, g25]);
    assert_eq!(ui.app.lib.games[ui.app.visible[2]].name, "Game 00");
    assert_eq!(ui.app.lib.games[ui.app.visible[3]].name, "Game 01");

    let slot = ui.app.visible.iter().position(|&i| i == g15).unwrap();
    ui.app.cursor.grid();
    ui.app.cursor.pos = slot;
    ui.press(Key::F);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while ui.app.scan.is_some() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(std::time::Duration::from_millis(5));
        ui.frame(vec![]);
    }
    assert!(
        ui.app.toasts.problem().is_none(),
        "{:?}",
        ui.app.toasts.problem()
    );
    assert_eq!(&ui.app.visible[..3], &[g10, g15, g25]);
    assert_eq!(ui.app.cursor.pos, 1);
    assert_eq!(ui.app.visible[ui.app.cursor.pos], g15);
}

#[test]
fn options_menu_walks_drills_and_closes_with_a_controller() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.press(Key::Home);
    ui.press(Key::ArrowRight);
    assert_eq!(ui.app.cursor.pos, 1);

    ui.app.open_menu = true;
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let focused_id = |ui: &Preview| ui.ctx.memory(|m| m.focused());
    let first = focused_id(&ui).expect("opening Options should focus its first row");
    let launch_rect = text_positions(&frame, "Play")[0];
    let first_rect = ui.ctx.read_response(first).unwrap().rect;
    assert!(
        first_rect.contains_rect(launch_rect) && first_rect.height() < 60.,
        "opening Options focused {first_rect:?} instead of 'Play' {launch_rect:?}"
    );

    let mut seen = vec![first];
    // Details, favorite, [desktop shortcut], Show in folder, Customize, Manage.
    let emulated = ui.app.lib.games[ui.app.visible[1]].install().is_some();
    for step in 0..5 + usize::from(emulated) {
        pad(&mut ui, size, Action::Down);
        ui.frame_at(size, vec![]);
        let now = focused_id(&ui).expect("focus should stay in Options");
        assert_ne!(
            now,
            *seen.last().unwrap(),
            "pad Down step {step} did not move focus in Options"
        );
        assert_eq!(
            ui.app.cursor.pos, 1,
            "library cursor moved while in Options"
        );
        seen.push(now);
    }
    let manage_rect = text_positions(&frame, "Manage")[0];
    let focused_rect = ui.ctx.read_response(*seen.last().unwrap()).unwrap().rect;
    assert!(
        focused_rect.contains_rect(manage_rect),
        "expected focus on Manage ({manage_rect:?}), got {focused_rect:?}"
    );

    // A controller opens submenus in place, with Right as well as A.
    pad(&mut ui, size, Action::Accept);
    ui.frame_at(size, vec![]);
    assert_eq!(ui.app.submenu, [menu::Submenu::Manage]);
    assert_eq!(ui.app.cursor.pos, 1);
    pad(&mut ui, size, Action::Back);
    ui.frame_at(size, vec![]);
    assert!(ui.app.submenu.is_empty());
    assert_eq!(focused_id(&ui), seen.last().copied());
    pad(&mut ui, size, Action::Right);
    ui.frame_at(size, vec![]);
    assert_eq!(ui.app.submenu, [menu::Submenu::Manage]);

    pad(&mut ui, size, Action::Back);
    ui.frame_at(size, vec![]);
    assert!(ui.app.submenu.is_empty());
    assert_eq!(focused_id(&ui), seen.last().copied());

    pad(&mut ui, size, Action::Back);
    ui.frame_at(size, vec![]);
    assert!(!Popup::is_any_open(&ui.ctx));
    assert_eq!(ui.app.cursor.pos, 1);
}

#[test]
fn stepping_to_the_last_options_row_scrolls_it_into_view() {
    let mut ui = Preview::new();
    let size = vec2(900., 420.);
    ui.app.open_menu = true;
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);

    for _ in 0..15 {
        ui.frame_at(
            size,
            vec![
                key(Key::ArrowDown, true, Modifiers::NONE),
                key(Key::ArrowDown, false, Modifiers::NONE),
            ],
        );
        ui.frame_at(size, vec![]);
    }
    let frame = ui.frame_at(size, vec![]);
    let focused = ui
        .ctx
        .memory(|m| m.focused())
        .expect("last menu row should be focused");
    let row = ui.ctx.read_response(focused).unwrap().rect;
    let (label_rect, clip) = frame
        .shapes
        .iter()
        .find_map(|item| {
            let Shape::Text(text) = &item.shape else {
                return None;
            };
            (text.galley.text() == "Library and view").then(|| {
                (
                    text.galley.rect.translate(text.pos.to_vec2()),
                    item.clip_rect,
                )
            })
        })
        .expect("last row 'Library and view' should be drawn after scrolling to it");
    assert!(
        row.contains_rect(label_rect),
        "focused row {row:?} does not contain 'Library and view' {label_rect:?}"
    );
    assert!(
        row.top() >= clip.top() - 1. && row.bottom() <= clip.bottom() + 1.,
        "focused row {row:?} outside menu visible clip {clip:?}"
    );
    assert!(
        Rect::from_min_size(Pos2::ZERO, size).contains_rect(row),
        "focused row {row:?} outside window {size:?}"
    );
}

#[test]
fn first_row_selection_ring_stays_inside_the_grid_clip_rect() {
    for cover_size in [
        store::CoverSize::Small,
        store::CoverSize::Medium,
        store::CoverSize::Large,
    ] {
        for size in [vec2(800., 540.), vec2(1180., 760.), vec2(1440., 900.)] {
            let mut ui = Preview::new();
            ui.app.cover_size = cover_size;
            ui.app.cursor.grid();
            ui.app.cursor.pos = 0;
            for _ in 0..30 {
                ui.frame_at(size, vec![]);
            }
            let frame = ui.frame_at(size, vec![]);
            // The selected game's platform color.
            let glow = logos::accent(ui.app.lib.games[ui.app.visible[0]].system);
            let ring = frame.shapes.iter().find_map(|item| {
                let Shape::Rect(rect) = &item.shape else {
                    return None;
                };
                (rect.fill == Color32::TRANSPARENT
                    && rect.stroke.width == 3.
                    && rect.stroke.color == glow
                    && rect.stroke_kind == StrokeKind::Outside)
                    .then_some((rect.rect.expand(rect.stroke.width), item.clip_rect))
            });
            let (outer, clip) = ring
                .unwrap_or_else(|| panic!("missing selection ring for {cover_size:?} at {size:?}"));
            assert!(
                outer.top() >= clip.top() - 0.5
                    && outer.bottom() <= clip.bottom() + 0.5
                    && outer.left() >= clip.left() - 0.5
                    && outer.right() <= clip.right() + 0.5,
                "{cover_size:?} at {size:?}: selection ring {outer:?} clipped by {clip:?}"
            );
        }
    }
}

#[test]
fn settings_drops_the_open_platforms_tint() {
    let mut ui = Preview::new();
    let plain = ui.app.backdrop_tint();
    ui.app.open(Scope::Platform("Nintendo 64".into()));
    let n64 = ui.app.backdrop_tint();
    assert_ne!(n64, plain);
    ui.app.settings = Some(SettingsTab::General);
    assert_eq!(ui.app.backdrop_tint(), plain);
    ui.app.settings = None;
    assert_eq!(ui.app.backdrop_tint(), n64);
}

#[test]
fn settings_hides_bar_and_search_and_restores_library_state() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.open(Scope::Platform("Game Boy Advance".into()));
    ui.press(Key::V);
    ui.press(Key::Home);
    for _ in 0..3 {
        ui.press(Key::ArrowRight);
    }
    assert_eq!(ui.app.cursor.pos, 3);
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);

    ui.frame_at(size, vec![]);
    let tile = ui.bar_tile("Settings").unwrap();
    ui.click(size, tile.center());
    assert_eq!(ui.app.settings, Some(SettingsTab::General));

    ui.frame_at(size, vec![]);
    let settings_frame = ui.frame_at(size, vec![]);
    assert!(text_positions(&settings_frame, "Search").is_empty());
    for hidden in ["Favorites", "Scan again"] {
        assert!(
            ui.bar_tile(hidden).is_none(),
            "{hidden:?} should not be drawn while Settings is open"
        );
    }
    let back = text_positions(&settings_frame, "Back")[0];
    ui.click(size, back.center());
    assert!(ui.app.settings.is_none());
    assert_eq!(ui.app.scope, Scope::Platform("Game Boy Advance".into()));
    assert_eq!(ui.app.cursor.pos, 3);
    assert_eq!(ui.app.layout(), store::ViewLayout::Carousel);
}

#[test]
fn controller_down_in_settings_moves_keyboard_focus() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.settings = Some(SettingsTab::General);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    assert!(ui.ctx.memory(|m| m.focused()).is_none());

    pad(&mut ui, size, Action::Down);
    ui.frame_at(size, vec![]);
    let first = ui
        .ctx
        .memory(|m| m.focused())
        .expect("pad Down in Settings should move keyboard focus");

    pad(&mut ui, size, Action::Down);
    ui.frame_at(size, vec![]);
    let second = ui.ctx.memory(|m| m.focused()).unwrap();
    assert_ne!(second, first);
}

#[test]
fn controller_buttons_setting_saves_and_survives_a_restart() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.settings = Some(SettingsTab::Appearance);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let playstation = text_positions(&frame, "PlayStation")[0];
    ui.click(size, playstation.center());
    assert_eq!(ui.app.buttons, store::Buttons::PlayStation);

    ui.app.view_saver = None;
    let Preview { app, .. } = ui;
    let location = app.location.clone();
    let store::Location::Temporary(root) = &location else {
        unreachable!()
    };
    assert_eq!(store::saved_buttons(&location), store::Buttons::PlayStation);

    let restarted = Preview::isolated(root.clone());
    assert_eq!(restarted.app.buttons, store::Buttons::PlayStation);
}

#[test]
fn a_submenu_by_the_right_edge_opens_left_level_with_its_row() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let menu = library_menu(&mut ui, size);
    let sort = text_positions(&menu, "Sort by")[0];
    let opened = open_submenu(&mut ui, size, &menu, "Sort by");
    let first = text_positions(&opened, "A to Z")[0];
    // The menu hugs the window's right edge, so its submenu goes left,
    // its first row on the line of the row that opened it.
    assert!(first.right() < sort.left(), "{first:?} {sort:?}");
    assert!(
        (first.center().y - sort.center().y).abs() < 1.,
        "{first:?} {sort:?}"
    );
}

#[test]
fn a_games_menu_holds_its_actions_and_cascades_for_the_mouse() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let frame = ui.frame_at(size, vec![]);
    let title = ui.app.lib.games[ui.app.visible[2]].name.clone();
    let pos = text_positions(&frame, &title)[0].center() - vec2(0., 60.);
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
    // The right-clicked game becomes the selected one, and the menu is its own.
    assert_eq!(ui.app.cursor.pos, 2);
    for row in [
        "Play",
        "Details…",
        "Add to favorites",
        "Customize",
        "Manage",
    ] {
        assert!(!text_positions(&menu, row).is_empty(), "{row}");
    }
    for row in [
        "Switch to Carousel",
        "Library and view",
        "Sort by",
        "New page…",
    ] {
        assert!(text_positions(&menu, row).is_empty(), "{row}");
    }
    // A submenu opens beside the menu, which stays as it was.
    let customize = open_submenu(&mut ui, size, &menu, "Customize");
    assert!(ui.app.submenu.is_empty());
    let play = text_positions(&customize, "Play")[0];
    let rename = text_positions(&customize, "Rename…")[0];
    assert!(rename.left() > play.right() || rename.right() < play.left());
    ui.press(Key::Escape);
    assert!(!Popup::is_any_open(&ui.ctx));
}

#[test]
fn a_menu_opened_at_the_window_corner_stays_inside_it() {
    let mut ui = Preview::new();
    let size = vec2(800., 540.);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    ui.app.open(Scope::Platform("Super Nintendo".into()));
    ui.frame_at(size, vec![]);
    // Nearer the corner than a menu is wide or tall.
    let corner = pos2(size.x - 100., size.y - bar::BAR_HEIGHT - 60.);
    ui.frame_at(size, vec![Event::PointerMoved(corner)]);
    for pressed in [true, false] {
        ui.frame_at(
            size,
            vec![Event::PointerButton {
                pos: corner,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    ui.frame_at(size, vec![]);
    let menu = ui.frame_at(size, vec![]);
    let sort = text_positions(&menu, "Sort by");
    assert!(
        !sort.is_empty() && screen.contains_rect(sort[0]),
        "{sort:?}"
    );
    let submenu = open_submenu(&mut ui, size, &menu, "Sort by");
    let choice = text_positions(&submenu, "Your order")[0];
    assert!(screen.contains_rect(choice), "{choice:?}");
}

#[test]
fn a_right_click_anywhere_in_the_library_opens_a_menu() {
    let size = vec2(1180., 760.);
    for carousel in [false, true] {
        let mut ui = Preview::new();
        if carousel {
            ui.app.set_layout(store::ViewLayout::Carousel);
        }
        let library = ui.frame_at(size, vec![]);
        let right_click = |ui: &mut Preview, at: Pos2| {
            ui.frame_at(size, vec![Event::PointerMoved(at)]);
            for pressed in [true, false] {
                let button = PointerButton::Secondary;
                let modifiers = Modifiers::NONE;
                let event = Event::PointerButton {
                    pos: at,
                    button,
                    pressed,
                    modifiers,
                };
                ui.frame_at(size, vec![event]);
            }
            ui.frame_at(size, vec![]);
            let menu = ui.frame_at(size, vec![]);
            ui.press(Key::Escape);
            ui.frame_at(size, vec![]);
            menu
        };
        // The page margin, the scroll bar's gutter and the space beside the
        // last column, near the bottom right corner.
        for dx in [12., 20., 30., 60., 120.] {
            let at = pos2(size.x - dx, size.y - bar::BAR_HEIGHT - 45.);
            let menu = right_click(&mut ui, at);
            assert!(
                !text_positions(&menu, "Sort by").is_empty(),
                "carousel={carousel} {at:?}"
            );
        }
        // A game's own menu, alone.
        let title = ui.app.lib.games[ui.app.visible[0]].name.clone();
        let card = if carousel {
            // The centered cover, above its caption and the slider.
            pos2(size.x / 2., size.y * 0.4)
        } else {
            text_positions(&library, &title)[0].center() - vec2(0., 60.)
        };
        let menu = right_click(&mut ui, card);
        assert!(
            !text_positions(&menu, "Customize").is_empty(),
            "carousel={carousel}"
        );
        assert!(
            text_positions(&menu, "Sort by").is_empty(),
            "carousel={carousel}"
        );
    }
}

#[test]
fn submenus_open_after_the_mouse_rests_and_survive_a_diagonal_move_into_them() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let mut time = 100.;
    // Frames at known times, so hover delays and pointer motion are real.
    let mut frame = |ui: &mut Preview, step: f64, events: Vec<Event>| {
        time += step;
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            events,
            ..Default::default()
        };
        ui.app.read_controls(&ui.ctx, &mut raw);
        ui.ctx.run(raw, |ctx| ui.app.draw(ctx))
    };
    let library = frame(&mut ui, 0.016, vec![]);
    let title = ui.app.lib.games[ui.app.visible[0]].name.clone();
    let game = text_positions(&library, &title)[0].center() - vec2(0., 60.);
    frame(&mut ui, 0.016, vec![Event::PointerMoved(game)]);
    for pressed in [true, false] {
        let button = PointerButton::Secondary;
        let modifiers = Modifiers::NONE;
        let event = Event::PointerButton {
            pos: game,
            button,
            pressed,
            modifiers,
        };
        frame(&mut ui, 0.016, vec![event]);
    }
    frame(&mut ui, 0.016, vec![]);
    let menu = frame(&mut ui, 0.016, vec![]);
    let customize = text_positions(&menu, "Customize")[0].center();
    let manage = text_positions(&menu, "Manage")[0].center();

    // Passing over a row opens nothing; resting on it does.
    frame(&mut ui, 0.016, vec![Event::PointerMoved(customize)]);
    let early = frame(&mut ui, 0.1, vec![]);
    assert!(text_positions(&early, "Rename…").is_empty());
    frame(&mut ui, 0.2, vec![]);
    let open = frame(&mut ui, 0.016, vec![]);
    let reset = text_positions(&open, "Reset game edits")[0].center();

    // Slowly, on a line across Manage into the submenu's last row: it
    // stays, though the pointer is over Manage for longer than the delay.
    let steps = 60;
    let mut over_manage = 0.;
    for i in 1..=steps {
        let at = customize + (reset - customize) * (i as f32 / steps as f32);
        if (at.y - manage.y).abs() < 15. && (at.x - manage.x).abs() < 100. {
            over_manage += 0.04;
        }
        let shown = frame(&mut ui, 0.04, vec![Event::PointerMoved(at)]);
        assert!(
            !text_positions(&shown, "Rename…").is_empty(),
            "closed at step {i}"
        );
    }
    assert!(over_manage > 0.22, "over Manage for {over_manage} s only");

    // Resting on Manage switches to its submenu.
    frame(&mut ui, 0.016, vec![Event::PointerMoved(manage)]);
    frame(&mut ui, 0.3, vec![]);
    let switched = frame(&mut ui, 0.016, vec![]);
    assert!(text_positions(&switched, "Rename…").is_empty());
    assert!(!text_positions(&switched, "Choose console & emulator…").is_empty());
}

#[test]
fn a_controller_walks_the_settings_sidebar_one_category_at_a_time() {
    use SettingsTab::*;
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.app.cursor.bar(ui.app.stops() - 1);
    settle(&mut ui, size, Action::Accept, "open Settings");
    // What the next frame shows: the page, and the outline on its category.
    let agree = |ui: &mut Preview, tab: SettingsTab, step: &str| {
        ui.frame_at(size, vec![]);
        assert_eq!(ui.app.settings, Some(tab), "{step}: the page shown");
        let focused = ui.ctx.memory(|m| m.focused());
        assert_eq!(focused, Some(Id::new(tab.row_id())), "{step}: the outline");
    };
    agree(&mut ui, General, "opened with a controller");
    for &tab in &SettingsTab::ALL[1..] {
        settle(&mut ui, size, Action::Down, "Down");
        agree(&mut ui, tab, "Down");
    }
    settle(&mut ui, size, Action::Down, "Down past the last");
    agree(&mut ui, About, "Down past the last");
    for &tab in SettingsTab::ALL.iter().rev().skip(1) {
        settle(&mut ui, size, Action::Up, "Up");
        agree(&mut ui, tab, "Up");
    }
    // Into the page and back to the same category.
    for &tab in &SettingsTab::ALL[..SettingsTab::ALL.len() - 1] {
        ui.app.settings = Some(tab);
        ui.ctx
            .memory_mut(|m| m.request_focus(Id::new(tab.row_id())));
        agree(&mut ui, tab, "picked");
        pad(&mut ui, size, Action::Right);
        ui.frame_at(size, vec![]);
        let inside = ui.ctx.memory(|m| m.focused());
        let rows = SettingsTab::ALL.map(|t| Some(Id::new(t.row_id())));
        assert!(
            inside.is_some() && !rows.contains(&inside),
            "{tab:?}: Right enters the page"
        );
        settle(&mut ui, size, Action::Left, "Left");
        agree(&mut ui, tab, "Left from the page");
    }
    // The arrow keys walk it the same way.
    ui.app.settings = Some(General);
    ui.ctx
        .memory_mut(|m| m.request_focus(Id::new(General.row_id())));
    agree(&mut ui, General, "picked");
    for &tab in &SettingsTab::ALL[1..3] {
        let down = vec![
            key(Key::ArrowDown, true, Modifiers::NONE),
            key(Key::ArrowDown, false, Modifiers::NONE),
        ];
        ui.frame_at(size, down);
        agree(&mut ui, tab, "ArrowDown");
    }
}

/// Gives `input` a frame, then runs frames only while the app asks for one,
/// as the event loop does. The frame it rests on must already show
/// everything, focus included: one more frame draws exactly the same.
fn settle(ui: &mut Preview, size: Vec2, input: Action, step: &str) -> Option<Id> {
    let idle = |out: &FullOutput| {
        out.viewport_output[&ViewportId::ROOT].repaint_delay > std::time::Duration::from_millis(100)
    };
    let mut out = pad(ui, size, input);
    for _ in 0..30 {
        if idle(&out) {
            let again = ui.frame_at(size, vec![]);
            assert!(
                out.shapes == again.shapes,
                "{step}: idle on a frame that is not final"
            );
            return ui.ctx.memory(|m| m.focused());
        }
        out = ui.frame_at(size, vec![]);
    }
    panic!("{step}: never idle");
}

#[test]
fn controller_menus_show_their_focus_without_waiting_for_another_press() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    settle(&mut ui, size, Action::Menu, "game menu").expect("the game menu focuses Play");
    for (steps, name) in [(5, "Customize"), (1, "Manage")] {
        for _ in 0..steps {
            settle(&mut ui, size, Action::Down, "Down").expect("Down keeps a row focused");
        }
        let row = ui.ctx.memory(|m| m.focused());
        settle(&mut ui, size, Action::Right, name).expect("a submenu focuses its first item");
        settle(&mut ui, size, Action::Back, "back from the submenu");
        let back = ui.ctx.memory(|m| m.focused());
        assert_eq!(
            back, row,
            "Back from {name} returns to the row that opened it"
        );
    }
}

#[test]
fn controller_focus_in_settings_pages_and_dialogs_is_drawn_before_the_app_rests() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.app.cursor.bar(ui.app.stops() - 1);
    settle(&mut ui, size, Action::Accept, "open Settings");
    settle(&mut ui, size, Action::Right, "into General").expect("a control in General");
    for _ in 0..4 {
        settle(&mut ui, size, Action::Down, "Down in General").expect("a control in General");
    }
    settle(&mut ui, size, Action::Back, "close Settings");
    assert!(ui.app.settings.is_none());
    // A dialog: rename the selected game.
    ui.app.rename = Some((ui.app.visible[0], "Game 00".into()));
    ui.frame_at(size, vec![]);
    for action in [Action::Down, Action::Right, Action::Left] {
        settle(&mut ui, size, action, "in the rename dialog").expect("a dialog control");
    }
}

#[test]
fn every_library_step_by_controller_is_drawn_before_the_app_rests() {
    use Action::*;
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    let walk = [
        Right,
        Right,
        Left,
        Down,
        Right,
        Right,
        Right,
        Left,
        Next,
        Previous,
        Accept,
        Up,
        Right,
        ToggleLayout,
        Right,
        Down,
        Down,
        Left,
        Up,
        ToggleLayout,
        Down,
    ];
    for action in walk {
        settle(&mut ui, size, action, &format!("{action:?}"));
    }
    // To the notifications and back.
    ui.app.toasts.push(toast::Kind::Error, "One");
    ui.app.toasts.push(toast::Kind::Warning, "Two");
    ui.app.cursor.bar(ui.app.stops() - 1);
    ui.frame_at(size, vec![]);
    for action in [Right, Up, Down, Back, Left] {
        settle(&mut ui, size, action, &format!("toasts {action:?}"));
    }
}

#[test]
fn toasts_let_the_app_rest_and_still_leave_on_time() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let at = |ui: &mut Preview, time: f64| {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            ..Default::default()
        };
        ui.app.read_controls(&ui.ctx, &mut raw);
        let out = ui.ctx.run(raw, |ctx| ui.app.draw(ctx));
        out.viewport_output[&ViewportId::ROOT].repaint_delay
    };
    let mut time = 100.;
    at(&mut ui, time);
    ui.app.toasts.push(toast::Kind::Error, "Waits for the user");
    // The fade in asks for frames; then nothing until the user acts.
    let mut delay = std::time::Duration::ZERO;
    for _ in 0..60 {
        time += 1. / 60.;
        delay = at(&mut ui, time);
    }
    assert_eq!(
        delay,
        std::time::Duration::MAX,
        "an error keeps the app drawing"
    );
    ui.app.toasts.push(toast::Kind::Success, "Leaves");
    for _ in 0..60 {
        time += 1. / 60.;
        delay = at(&mut ui, time);
    }
    let due = delay.as_secs_f64();
    assert!(
        (2.5..4.).contains(&due),
        "wakes when the success runs out, not before: {due}"
    );
    // The one frame that comes then, after a long quiet gap, retires it.
    time += due;
    at(&mut ui, time);
    for _ in 0..30 {
        time += 1. / 60.;
        at(&mut ui, time);
    }
    assert_eq!(ui.app.toasts.titles(), (vec!["Waits for the user"], vec![]));
}

#[test]
fn carousel_actions_take_the_titled_game_while_the_covers_still_glide() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    pad(&mut ui, size, Action::ToggleLayout);
    ui.frame_at(size, vec![]);
    for _ in 0..3 {
        pad(&mut ui, size, Action::Right);
    }
    let out = pad(&mut ui, size, Action::Details);
    let gliding = out.viewport_output[&ViewportId::ROOT]
        .repaint_delay
        .is_zero();
    assert!(gliding, "the covers are still moving");
    let titled = ui.app.visible[ui.app.cursor.pos];
    assert_eq!(ui.app.cursor.pos, 3);
    let details = ui.app.details.as_ref().expect("Details opened");
    assert_eq!(
        details.index, titled,
        "Details is for the game the title names"
    );
}

#[test]
fn toasts_never_cover_the_carousel_caption_at_any_size() {
    // The recorded window, a smaller one, and the recorded one at 150 %.
    for size in [vec2(1174., 784.), vec2(960., 640.), vec2(783., 523.)] {
        for count in 1..=3 {
            let mut ui = Preview::new();
            ui.frame_at(size, vec![]);
            pad(&mut ui, size, Action::ToggleLayout);
            let toasts: [&dyn Fn(&mut toast::Toasts); 3] = [
                &|t| {
                    t.push(toast::Kind::Success, "Desktop shortcut created")
                        .body("The Legend of Zelda - Ocarina of Time Master Quest (USA) (GameCube Edition)")
                        .action("Show in folder", toast::Action::ShowInFolder("x".into()));
                },
                &|t| {
                    t.push(toast::Kind::Error, "Couldn't start Dolphin")
                        .body("Addedami couldn't find D:\\Emulators\\Dolphin\\Dolphin.exe. It may have been moved or deleted.");
                },
                &|t| {
                    t.push(toast::Kind::Warning, "Drop skipped 2 files");
                },
            ];
            for push in &toasts[..count] {
                push(&mut ui.app.toasts);
            }
            for _ in 0..40 {
                ui.frame_at(size, vec![]);
            }
            let keep = ui.app.keep_clear.clone();
            assert!(keep.len() >= 2, "{size:?}: the caption reports its room");
            let screen = ui.ctx.content_rect();
            for id in ui.app.toasts.ids() {
                let rect = ui.ctx.memory(|m| m.area_rect(id)).expect("toast on screen");
                assert!(
                    screen.contains_rect(rect),
                    "{size:?} {count}: toast off screen {rect:?}"
                );
                for k in &keep {
                    assert!(
                        !rect.intersects(*k),
                        "{size:?} {count}: toast {rect:?} covers {k:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_controller_menu_shows_buttons_not_keys_and_keeps_its_size() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    pad(&mut ui, size, Action::Right);
    pad(&mut ui, size, Action::Menu);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    assert!(
        !text_positions(&frame, "Details…").is_empty(),
        "the game menu is open"
    );
    let menu = ui
        .ctx
        .memory(|m| m.area_rect(Id::new(menu::OPTIONS)))
        .expect("menu");
    let in_menu = |frame: &FullOutput, key: &str| {
        // The shortcut column at the menu's right edge; shapes of every layer
        // come back, cards behind the menu included.
        (text_positions(frame, key).iter())
            .any(|r| menu.contains_rect(*r) && r.right() > menu.right() - 30.)
    };
    for key in ["Enter", "I", "F"] {
        assert!(
            !in_menu(&frame, key),
            "keyboard key {key} shown to a controller"
        );
    }
    // The mouse moves: desktop shortcuts again, in the same room.
    ui.frame_at(size, vec![Event::PointerMoved(pos2(40., 400.))]);
    let frame = ui.frame_at(size, vec![]);
    for key in ["Enter", "I", "F"] {
        assert!(
            in_menu(&frame, key),
            "keyboard key {key} missing for the mouse"
        );
    }
    let after = ui
        .ctx
        .memory(|m| m.area_rect(Id::new(menu::OPTIONS)))
        .expect("menu");
    assert_eq!(menu, after, "switching input moved the menu");
}

#[test]
fn a_resting_mouse_lights_nothing_once_the_controller_moves() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.app.settings = Some(SettingsTab::General);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let library = text_positions(&frame, "Library")[0].center();
    ui.frame_at(size, vec![Event::PointerMoved(library)]);
    let row = Id::new(SettingsTab::Library.row_id());
    assert!(
        ui.ctx.read_response(row).unwrap().hovered(),
        "the mouse rests on Library"
    );
    pad(&mut ui, size, Action::Down);
    ui.frame_at(size, vec![]);
    assert!(
        !ui.ctx.read_response(row).unwrap().hovered(),
        "Library still lit under a resting pointer"
    );
    // The mouse moves again: back to normal desktop hover.
    ui.frame_at(size, vec![Event::PointerMoved(library + vec2(2., 0.))]);
    assert!(ui.ctx.read_response(row).unwrap().hovered());
}

#[test]
fn triggers_open_settings_and_the_library_menu_and_come_back_to_the_same_place() {
    use Action::*;
    let size = vec2(1180., 760.);
    // From the grid, scrolled; the carousel; and the platform bar.
    for start in ["grid", "carousel", "bar"] {
        let mut ui = Preview::new();
        ui.frame_at(size, vec![]);
        ui.frame_at(size, vec![]);
        if start != "grid" {
            pad(&mut ui, size, ToggleLayout);
        }
        if start != "grid" {
            pad(&mut ui, size, Next);
        }
        for _ in 0..9 {
            pad(&mut ui, size, if start == "grid" { Down } else { Right });
        }
        if start == "bar" {
            pad(&mut ui, size, Down);
            pad(&mut ui, size, Right);
        }
        // Let the covers finish gliding.
        for _ in 0..300 {
            ui.frame_at(size, vec![]);
        }
        let before = (
            ui.app.cursor.pos,
            ui.app.cursor.area,
            ui.app.cursor.stop,
            ui.app.scope.clone(),
        );
        let offset = ui.app.cursor.offset();
        assert!(
            start != "grid" || offset > 0.,
            "the grid scrolled: {before:?} {offset} of {}",
            ui.app.visible.len()
        );

        // RT: Settings, with its category focused from the first frame.
        let focused = settle(&mut ui, size, Settings, "RT opens Settings");
        assert_eq!(ui.app.settings, Some(SettingsTab::General), "{start}");
        assert_eq!(
            focused,
            Some(Id::new(SettingsTab::General.row_id())),
            "{start}"
        );
        // RT again: the library as it was.
        settle(&mut ui, size, Settings, "RT leaves Settings");
        assert!(ui.app.settings.is_none(), "{start}");
        let after = (
            ui.app.cursor.pos,
            ui.app.cursor.area,
            ui.app.cursor.stop,
            ui.app.scope.clone(),
        );
        assert_eq!(after, before, "{start}: back where it was");
        assert_eq!(ui.app.cursor.offset(), offset, "{start}: same scroll");

        // LT: the library's menu, its first command focused; LT closes it.
        let focused = settle(&mut ui, size, LibraryMenu, "LT opens the library menu");
        assert!(
            Popup::is_id_open(&ui.ctx, Id::new(menu::OPTIONS)),
            "{start}"
        );
        assert!(
            !ui.app.menu_game,
            "{start}: the library's menu, not the game's"
        );
        assert!(focused.is_some(), "{start}: a command is focused");
        settle(&mut ui, size, LibraryMenu, "LT closes it");
        assert!(!Popup::is_any_open(&ui.ctx), "{start}");
        let after = (
            ui.app.cursor.pos,
            ui.app.cursor.area,
            ui.app.cursor.stop,
            ui.app.scope.clone(),
        );
        assert_eq!(after, before, "{start}: the menu moved nothing");
    }
}

#[test]
fn triggers_wait_for_dialogs_menus_and_typing() {
    use Action::*;
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    // A dialog: neither trigger does anything.
    ui.app.rename = Some((ui.app.visible[0], "Game 00".into()));
    ui.frame_at(size, vec![]);
    for trigger in [Settings, LibraryMenu] {
        pad(&mut ui, size, trigger);
        ui.frame_at(size, vec![]);
        assert!(
            ui.app.settings.is_none() && ui.app.rename.is_some(),
            "{trigger:?} over a dialog"
        );
    }
    ui.app.rename = None;
    // The game's menu: RT waits, LT closes it.
    pad(&mut ui, size, Menu);
    ui.frame_at(size, vec![]);
    pad(&mut ui, size, Settings);
    ui.frame_at(size, vec![]);
    assert!(
        ui.app.settings.is_none() && Popup::is_any_open(&ui.ctx),
        "RT over a menu"
    );
    pad(&mut ui, size, LibraryMenu);
    ui.frame_at(size, vec![]);
    assert!(!Popup::is_any_open(&ui.ctx), "LT closes an open menu");
    // Typing a search: the first press leaves the field, nothing opens.
    ui.ctx.memory_mut(|m| m.request_focus(Id::new(SEARCH)));
    ui.frame_at(size, vec![]);
    pad(&mut ui, size, Settings);
    ui.frame_at(size, vec![]);
    assert!(ui.app.settings.is_none(), "RT while typing");
    assert_ne!(ui.ctx.memory(|m| m.focused()), Some(Id::new(SEARCH)));
    // In Settings with its accent picker open, RT waits for the picker.
    ui.app.settings = Some(SettingsTab::Appearance);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let custom = text_positions(&frame, "Custom")[0].center();
    ui.click(size, custom);
    ui.frame_at(size, vec![]);
    assert!(Popup::is_any_open(&ui.ctx), "the picker is open");
    pad(&mut ui, size, Settings);
    ui.frame_at(size, vec![]);
    assert!(
        ui.app.settings.is_some(),
        "RT left Settings over its picker"
    );
}

#[test]
fn switching_to_a_controller_moves_nothing_in_the_header_or_bar() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    let rects = |ui: &Preview| {
        let mut all: Vec<(Id, Rect)> = ui.ctx.viewport(|v| {
            (v.prev_pass.widgets.layer_ids())
                .flat_map(|layer| v.prev_pass.widgets.get_layer(layer))
                .filter(|w| {
                    w.rect.top() < header::HEADER_HEIGHT
                        || w.rect.bottom() > size.y - bar::BAR_HEIGHT
                })
                .map(|w| (w.id, w.rect))
                .collect()
        });
        all.sort_by_key(|(id, _)| id.value());
        all
    };
    ui.frame_at(size, vec![Event::PointerMoved(pos2(600., 300.))]);
    ui.frame_at(size, vec![]);
    let mouse = rects(&ui);
    pad(&mut ui, size, Action::Down);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    assert!(ui.app.cursor.gamepad && ui.app.cursor.area != Area::Mouse);
    assert_eq!(rects(&ui), mouse, "the controller's glyphs moved something");
}

#[test]
fn the_library_menu_shows_the_view_button_to_a_controller() {
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    ui.frame_at(size, vec![]);
    // The very first press: nothing else has put the mouse aside.
    pad(&mut ui, size, Action::LibraryMenu);
    ui.frame_at(size, vec![]);
    let frame = ui.frame_at(size, vec![]);
    let menu = ui
        .ctx
        .memory(|m| m.area_rect(Id::new(menu::OPTIONS)))
        .expect("menu");
    let key_v = |frame: &FullOutput| {
        (text_positions(frame, "V").iter())
            .any(|r| menu.contains_rect(*r) && r.right() > menu.right() - 30.)
    };
    assert!(!text_positions(&frame, "Switch to Carousel").is_empty());
    assert!(!key_v(&frame), "the V key shown to a controller");
    ui.frame_at(size, vec![Event::PointerMoved(pos2(40., 400.))]);
    let frame = ui.frame_at(size, vec![]);
    assert!(key_v(&frame), "the V key missing for the mouse");
}

#[test]
fn select_and_v_switch_the_view_from_an_open_menu() {
    use store::ViewLayout::{Carousel, Grid};
    let mut ui = Preview::new();
    let size = vec2(1180., 760.);
    ui.frame_at(size, vec![]);
    for (menu, layout) in [(Action::LibraryMenu, Carousel), (Action::Menu, Grid)] {
        settle(&mut ui, size, menu, "open the menu");
        assert!(Popup::is_any_open(&ui.ctx));
        settle(&mut ui, size, Action::ToggleLayout, "Select");
        assert_eq!(ui.app.layout(), layout);
        assert!(!Popup::is_any_open(&ui.ctx), "the menu closed");
    }
    settle(&mut ui, size, Action::LibraryMenu, "open the menu");
    ui.press(Key::V);
    assert_eq!(ui.app.layout(), Carousel);
    assert!(!Popup::is_any_open(&ui.ctx));
}

#[test]
fn favorite_and_details_work_from_a_games_open_menu_but_not_the_librarys() {
    let size = vec2(1180., 760.);
    let mut ui = Preview::new();
    ui.frame_at(size, vec![]);
    pad(&mut ui, size, Action::Right);
    let index = ui.app.visible[ui.app.cursor.pos];
    let name = ui.app.lib.games[index].name.clone();
    let favorite = |ui: &mut Preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while ui.app.scan.is_some() {
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
            ui.frame_at(size, vec![]);
        }
        let problem = ui.app.toasts.problem();
        assert!(problem.is_none(), "{problem:?}");
        let game = ui.app.lib.games.iter().find(|g| g.name == name);
        game.unwrap().favorite
    };
    let before = favorite(&mut ui);

    // The library's menu has no such rows.
    settle(&mut ui, size, Action::LibraryMenu, "library menu");
    pad(&mut ui, size, Action::Favorite);
    pad(&mut ui, size, Action::Details);
    assert!(Popup::is_any_open(&ui.ctx) && ui.app.details.is_none());
    assert_eq!(favorite(&mut ui), before);
    settle(&mut ui, size, Action::LibraryMenu, "close it");

    // X on a controller, then F on the keyboard.
    settle(&mut ui, size, Action::Menu, "game menu");
    pad(&mut ui, size, Action::Favorite);
    assert_ne!(favorite(&mut ui), before);
    assert!(!Popup::is_any_open(&ui.ctx));
    settle(&mut ui, size, Action::Menu, "game menu");
    ui.press(Key::F);
    assert_eq!(favorite(&mut ui), before);

    settle(&mut ui, size, Action::Menu, "game menu");
    ui.press(Key::I);
    let details = ui.app.details.as_ref().expect("Details opened");
    assert_eq!(ui.app.lib.games[details.index].name, name);
    assert!(!Popup::is_any_open(&ui.ctx));
}
