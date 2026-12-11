use super::*;
use std::fs;

struct Preview {
    ctx: Context,
    app: App,
    _root: tempfile::TempDir,
}

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

impl Preview {
    fn new() -> Self {
        let ctx = Context::default();
        let mut app = App::empty(&ctx);
        let root = tempfile::tempdir().unwrap();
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
        app.scan = Some(rx);
        let mut preview = Self {
            ctx,
            app,
            _root: root,
        };
        preview.frame(vec![]);
        preview
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.frame_at(vec2(1180., 760.), events);
    }

    fn frame_at(&mut self, size: Vec2, events: Vec<Event>) -> FullOutput {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        self.app.read_controls(&self.ctx, &mut raw);
        self.ctx.run(raw, |ctx| self.app.draw(ctx))
    }

    fn click(&mut self, size: Vec2, pos: Pos2) {
        self.frame_at(size, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame_at(
                size,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    }

    fn press(&mut self, button: Key) {
        self.frame(vec![
            key(button, true, Modifiers::NONE),
            key(button, false, Modifiers::NONE),
        ]);
    }
}

fn text_positions(frame: &FullOutput, label: &str) -> Vec<Rect> {
    frame
        .shapes
        .iter()
        .filter_map(|item| {
            let Shape::Text(text) = &item.shape else {
                return None;
            };
            (text.galley.text() == label).then(|| text.galley.rect.translate(text.pos.to_vec2()))
        })
        .collect()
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
