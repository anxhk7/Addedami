//! Installed build check. The caller cannot supply a profile, game or executable.
use super::{Change, Edits, Library, Result, Update, fs, run_at};
use serde_json::json;

pub fn check_migration() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let profile = scratch.path().join("Addedami");
    let root = scratch.path().join("Addedami Native");
    fs::create_dir(&profile)?;
    let exe = profile.join("mGBA.exe");
    let game = profile.join("Test & demo.gba");
    fs::write(&exe, [])?;
    fs::write(&game, [])?;
    let paths = profile.join("emulators.json");
    let entries = profile.join("library.json");
    let emulators = json!({"mgba": exe}).to_string();
    let source =
        |name: &str| json!([{"emulator": "mgba", "target": game, "name": name}]).to_string();
    fs::write(&paths, &emulators)?;
    fs::write(&entries, source("Original"))?;

    // Every operation reopens SQLite, just as it does after an app restart.
    let run = |change| run_at(&root, change, None, Some(&profile));
    let check = |change, imported, name: &str, favorite| -> Result<Box<Library>> {
        let Update::Scanned(lib) = run(change)? else {
            return Err("Expected a library scan".into());
        };
        if !lib.issues.is_empty()
            || !lib.import_ready
            || lib.imported != imported
            || lib.games.len() != 1
            || lib.games[0].name != name
            || lib.games[0].favorite != favorite
            || lib.games[0].path != game
        {
            return Err(format!("Unexpected library state for {name}").into());
        }
        Ok(lib)
    };
    let backup = |reason: &str| -> Result<String> {
        let Update::Backups(files) = run(Change::Backups)? else {
            return Err("Expected a backup list".into());
        };
        files
            .into_iter()
            .find(|file| file.name.contains(reason))
            .map(|file| file.name)
            .ok_or_else(|| format!("Missing {reason} backup").into())
    };

    let first = check(Change::Refresh, false, "Original", false)?;
    if !first.first_run {
        return Err("Expected a new native library".into());
    }
    check(Change::Import(first.legacy), true, "Original", false)?;
    let previous = backup("before-import")?;
    if fs::read_to_string(&entries)? != source("Original") {
        return Err("Import changed the source library".into());
    }
    fs::write(&entries, source("Changed"))?;
    run(Change::Edit(
        0,
        game.clone(),
        Edits {
            favorite: Some(true),
            ..Default::default()
        },
    ))?;
    check(Change::Refresh, true, "Original", true)?;
    check(Change::Restore(previous), false, "Changed", false)?;
    check(
        Change::Restore(backup("before-restore")?),
        true,
        "Original",
        true,
    )?;
    check(Change::UseLive, false, "Changed", true)?;
    if fs::read_to_string(paths)? != emulators || fs::read_to_string(entries)? != source("Changed")
    {
        return Err("Recovery changed the source profile".into());
    }
    scratch.close()?;
    Ok(())
}

#[test]
fn installed_migration_check_round_trips_without_a_user_profile() {
    check_migration().unwrap();
}
