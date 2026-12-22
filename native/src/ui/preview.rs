//! Exercise the installed UI without opening a window or accepting external paths.
use super::*;
use std::{
    fs,
    sync::Arc,
    time::{Duration, Instant},
};

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) struct Preview {
    pub(super) ctx: Context,
    pub(super) app: App,
}

pub(super) fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

impl Preview {
    pub(super) fn isolated(root: Arc<tempfile::TempDir>) -> Self {
        let ctx = Context::default();
        let app = App::empty(&ctx, store::Location::Temporary(root));
        Self { ctx, app }
    }

    pub(super) fn frame(&mut self, events: Vec<Event>) {
        self.frame_at(vec2(1180., 760.), events);
    }

    pub(super) fn frame_at(&mut self, size: Vec2, events: Vec<Event>) -> FullOutput {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        self.app.read_controls(&self.ctx, &mut raw);
        self.ctx.run(raw, |ctx| self.app.draw(ctx))
    }

    pub(super) fn click(&mut self, size: Vec2, pos: Pos2) {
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

    /// The bottom bar's category, Scan again or Settings button, which show
    /// no text to look for.
    pub(super) fn bar_tile(&self, label: &str) -> Option<Rect> {
        let tile = self.ctx.read_response(Id::new(("bar", label)))?;
        Some(tile.rect)
    }

    pub(super) fn press(&mut self, button: Key) {
        self.frame(vec![
            key(button, true, Modifiers::NONE),
            key(button, false, Modifiers::NONE),
        ]);
    }
}

pub(super) fn text_positions(frame: &FullOutput, label: &str) -> Vec<Rect> {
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

#[cfg(test)]
pub(super) fn image_positions(frame: &FullOutput, image: TextureId) -> Vec<Rect> {
    let shapes = frame.shapes.iter();
    shapes
        .filter_map(|item| match &item.shape {
            Shape::Mesh(mesh) if mesh.texture_id == image => Some(mesh.calc_bounds()),
            // How buttons draw theirs.
            Shape::Rect(rect)
                if rect
                    .brush
                    .as_ref()
                    .is_some_and(|b| b.fill_texture_id == image) =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect()
}

impl Preview {
    fn wait(&mut self) -> Check {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.app.scan.is_some() || self.app.starting.is_some() {
            if Instant::now() >= deadline {
                return Err("Timed out waiting for the library or emulator".into());
            }
            thread::sleep(Duration::from_millis(5));
            self.frame(vec![]);
        }
        if let Some(error) = self.app.toasts.problem() {
            return Err(error.into());
        }
        Ok(())
    }

    fn choose(&mut self, label: &str) -> Check {
        self.wait()?;
        // Newly opened windows first measure their contents, then center them,
        // and toasts take 0.2 s to slide off the bar after Settings closes.
        let size = vec2(1180., 760.);
        for _ in 0..15 {
            self.frame_at(size, vec![]);
        }
        let frame = self.frame_at(size, vec![]);
        let button = text_positions(&frame, label)
            .first()
            .copied()
            .or_else(|| self.bar_tile(label))
            .ok_or_else(|| format!("Missing control: {label}"))?;
        self.click(size, button.center());
        self.wait()
    }

    fn restore(&mut self, reason: &str) -> Check {
        self.choose("Settings")?;
        self.choose("Advanced")?;
        self.choose("Backups…")?;
        self.choose("Restore…")?;
        let file = self
            .app
            .restore
            .and_then(|i| self.app.backups.as_ref()?.get(i));
        if !file.is_some_and(|f| f.name.contains(reason)) {
            return Err(format!("Expected a {reason} backup").into());
        }
        self.choose("Restore library")
    }
}

pub fn check_migration() -> Check {
    let scratch = Arc::new(tempfile::tempdir()?);
    let profile = scratch.path().join("Addedami");
    fs::create_dir(&profile)?;
    let exe = profile.join("mGBA.exe");
    let game = profile.join("Test & demo.gba");
    fs::write(&exe, [])?;
    fs::write(&game, [])?;
    let paths = profile.join("emulators.json");
    let entries = profile.join("library.json");
    let emulators = serde_json::json!({"mgba": exe}).to_string();
    let source = |name: &str| {
        serde_json::json!([{"emulator": "mgba", "target": game, "name": name}]).to_string()
    };
    fs::write(&paths, &emulators)?;
    fs::write(&entries, source("Original"))?;

    let check = |ui: &Preview, imported, name: &str, favorite| -> Check {
        let lib = &ui.app.lib;
        if !lib.issues.is_empty()
            || !lib.import_ready
            || ui.app.art.is_some()
            || lib.imported != imported
            || ui.app.visible != [0]
            || lib.games.len() != 1
            || lib.games[0].name != name
            || lib.games[0].favorite != favorite
            || lib.games[0].path != game
        {
            return Err(format!("Unexpected library state for {name}").into());
        }
        Ok(())
    };
    let mut ui = Preview::isolated(scratch.clone());
    ui.app.run(&ui.ctx, Change::Refresh);
    ui.wait()?;
    check(&ui, false, "Original", false)?;
    ui.choose("Review import…")?;
    ui.choose("Import snapshot")?;
    check(&ui, true, "Original", false)?;
    if fs::read_to_string(&entries)? != source("Original") {
        return Err("Import changed the source library".into());
    }
    fs::write(&entries, source("Changed"))?;
    ui.press(Key::Home);
    ui.press(Key::F);
    ui.wait()?;
    ui.choose("Scan again")?;
    check(&ui, true, "Original", true)?;
    ui.restore("before-import")?;
    check(&ui, false, "Changed", false)?;
    ui.restore("before-restore")?;
    check(&ui, true, "Original", true)?;
    ui.choose("Settings")?;
    ui.choose("Advanced")?;
    ui.choose("Review import")?;
    ui.choose("Switch back to live data")?;
    check(&ui, false, "Changed", true)?;
    if fs::read_to_string(paths)? != emulators || fs::read_to_string(entries)? != source("Changed")
    {
        return Err("Recovery changed the source profile".into());
    }
    drop(ui);
    Arc::into_inner(scratch)
        .ok_or("Profile still in use")?
        .close()?;
    Ok(())
}

#[test]
fn installed_migration_check_round_trips_through_the_dialogs() {
    check_migration().unwrap();
}

#[test]
#[ignore = "starts a temporary Windows argument recorder from the imported grid"]
fn windows_launch_profiles_from_imported_card() {
    let scratch = Arc::new(tempfile::tempdir().unwrap());
    let profile = scratch.path().join("Addedami");
    fs::create_dir(&profile).unwrap();
    let exe = profile.join("mGBA.exe");
    let game = profile.join("Demo & 星.gba");
    let status = std::process::Command::new("rustc")
        .args(["src/library/tests/recorder.rs", "-o"])
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success());
    fs::write(&game, []).unwrap();
    fs::write(
        profile.join("emulators.json"),
        serde_json::json!({"mgba": exe}).to_string(),
    )
    .unwrap();
    let entries = profile.join("library.json");
    fs::write(
        &entries,
        serde_json::json!([{"emulator": "mgba", "target": game, "name": "Demo"}]).to_string(),
    )
    .unwrap();

    let mut ui = Preview::isolated(scratch);
    ui.app.run(&ui.ctx, Change::Refresh);
    ui.choose("Review import…").unwrap();
    ui.choose("Import snapshot").unwrap();
    fs::write(&entries, "[]").unwrap();
    ui.choose("Scan again").unwrap();
    let log = profile.join("received.txt");
    assert!(!log.exists());
    ui.choose("Demo").unwrap();
    let received = fs::read_to_string(log).unwrap();
    assert_eq!(
        received,
        format!("{}\n{}", profile.display(), game.display())
    );
}
