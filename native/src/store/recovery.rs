use super::{Connection, Duration, Path, Result, Store, VERSION, fs};
use rusqlite::{
    ErrorCode, MAIN_DB,
    backup::{Backup, StepResult},
};
use tempfile::NamedTempFile;

pub struct BackupFile {
    pub name: String,
    pub bytes: u64,
}

pub(super) fn list(root: &Path) -> Result<Vec<BackupFile>> {
    let files = match fs::read_dir(root.join("backups")) {
        Ok(files) => files,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut backups = Vec::new();
    for entry in files {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type()?.is_file() && name.ends_with(".sqlite3") {
            backups.push(BackupFile {
                name,
                bytes: entry.metadata()?.len(),
            });
        }
    }
    backups.sort_unstable_by(|a, b| b.name.cmp(&a.name));
    Ok(backups)
}

fn check(db: &Connection) -> Result<()> {
    let status: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if status != "ok" {
        return Err(format!("SQLite validation failed. {status}").into());
    }
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if !(1..=VERSION).contains(&version) {
        return Err(format!("Unsupported backup version {version}").into());
    }
    let mut schema =
        db.prepare("SELECT type,name FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*'")?;
    let mut tables = std::collections::HashSet::new();
    for row in schema.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (kind, name) = row?;
        if kind != "table" {
            return Err("Unexpected object in the backup.".into());
        }
        tables.insert(name);
    }
    for (since, table, columns) in [
        (1, "emulators", "id,path"),
        (1, "folders", "emulator,id,path"),
        (
            1,
            "edits",
            if version < 9 {
                "id,title,favorite,hidden"
            } else {
                "id,title,favorite,hidden,page"
            },
        ),
        (1, "legacy", "id,profile"),
        (1, "discs", "id,size,created,modified,system,code"),
        (2, "covers", "id,png"),
        (2, "artwork_settings", "id,downloads"),
        (3, "game_matches", "id,emulator,system"),
        (4, "game_files", "id,path"),
        (5, "launch_settings", "id,emulator,settings"),
        (6, "view_layouts", "view,layout"),
        (7, "programs", "id,path,target,arguments,start_in,game"),
        (8, "kinds_off", "id"),
        (9, "pages", if version < 10 { "name" } else { "name,icon" }),
        (11, "view_sorts", "view,sort"),
        (12, "view_orders", "view,id,position"),
        (13, "settings", "id,value"),
    ] {
        if since > version {
            continue;
        }
        if !tables.remove(table) {
            return Err(format!("Backup is missing {table}.").into());
        }
        db.prepare(&format!("SELECT {columns} FROM {table} LIMIT 0"))?;
    }
    if !tables.is_empty() {
        return Err("Unrecognized tables in backup.".into());
    }
    Ok(())
}

// SQLite's online backup includes committed WAL pages. Publish the copy only
// after checking it, and never overwrite a previous recovery point.
pub(super) fn save(db: &Connection, reason: &str) -> Result<()> {
    let root = Path::new(db.path().ok_or("No database path")?)
        .parent()
        .ok_or("Missing library folder")?;
    let folder = root.join("backups");
    fs::create_dir_all(&folder)?;
    let stamp: String = db.query_row(
        "SELECT strftime('%Y-%m-%d_%H-%M-%f','now','localtime')",
        [],
        |r| r.get(0),
    )?;
    let temp = NamedTempFile::new_in(&folder)?.into_temp_path();
    db.backup(MAIN_DB, &temp, None)?;
    check(&Store::reader(&temp)?.0)?;
    let token = temp.file_name().unwrap().to_string_lossy();
    let token = token.trim_start_matches(".tmp");
    let path = folder.join(format!("{stamp}_{reason}_{token}.sqlite3"));
    temp.persist_noclobber(path)?;
    Ok(())
}

pub(super) fn restore(path: &Path, name: &str) -> Result<()> {
    let root = path.parent().ok_or("Missing library folder")?;
    if !list(root)?.iter().any(|b| b.name == name) {
        return Err("Choose an existing local backup.".into());
    }
    // Migrate a private working copy. Never write to the selected backup.
    let source = root.join("backups").join(name);
    let temp = NamedTempFile::new_in(root)?.into_temp_path();
    Store::reader(&source)?.0.backup(MAIN_DB, &temp, None)?;
    let copy = Connection::open(&temp)?;
    check(&copy)?;
    let staged = Store::initialize(copy, false)?;
    staged.artwork()?;
    staged.sources()?;
    staged.edits()?;
    staged.matches()?;
    staged.discs()?;
    staged.view_layouts()?;
    staged.view_sorts()?;
    staged.view_orders()?;
    staged.accent()?;
    staged.appearance()?;
    staged.kinds_off()?;
    staged.pages()?;
    if let Some(profile) = staged.snapshot()? {
        profile.validate()?;
    }
    if !path.try_exists()? {
        drop(staged);
        temp.persist_noclobber(path)?;
        return Ok(());
    }

    let mut active = Connection::open(path)?;
    active.busy_timeout(Duration::from_secs(2))?;
    let integrity = match active.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)) {
        Ok(1..=VERSION) => {
            active.query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0))
        }
        Ok(other) => return Err(format!("Cannot replace library version {other}.").into()),
        Err(e) => Err(e),
    };
    let damaged = match integrity {
        Ok(status) => status != "ok",
        Err(e)
            if matches!(
                e.sqlite_error_code(),
                Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
            ) =>
        {
            true
        }
        Err(e) => return Err(e.into()),
    };
    if damaged {
        drop(active);
        drop(staged);
        return replace_damaged(path, temp);
    }
    save(&active, "before-restore")?;
    // One SQLite transaction leaves existing reader connections valid and
    // rolls back if copying fails or a writer has the database locked.
    let restore = Backup::new(&staged.0, &mut active)?;
    if restore.step(-1)? != StepResult::Done {
        return Err("Library busy. Close other copies of Addedami and try again.".into());
    }
    Ok(())
}

fn replace_damaged(path: &Path, staged: tempfile::TempPath) -> Result<()> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(suffix);
        if Path::new(&sidecar).try_exists()? {
            return Err(
                "SQLite side files are present. Close other copies of Addedami before recovery."
                    .into(),
            );
        }
    }
    let folder = path.parent().unwrap().join("backups");
    let preserved = tempfile::Builder::new()
        .prefix("damaged-")
        .suffix(".bin")
        .tempfile_in(folder)?;
    let mut input = fs::File::open(path)?;
    let size = input.metadata()?.len();
    if std::io::copy(&mut input, &mut preserved.as_file())? != size {
        return Err("The damaged file changed during recovery.".into());
    }
    preserved.as_file().sync_all()?;
    preserved.keep()?;
    drop(input);
    staged.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests;
