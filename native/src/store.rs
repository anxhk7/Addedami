use crate::library::{self, Folder, Legacy, Library, Sources, key};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Default)]
pub struct Edits {
    pub title: Option<String>,
    pub favorite: Option<bool>,
    pub hidden: Option<bool>,
}

pub enum Change {
    Refresh,
    Emulator(String, Option<PathBuf>),
    AddFolder(String, PathBuf),
    RemoveFolder(Folder),
    Locate(Folder, PathBuf),
    Match(PathBuf, Option<GameMatch>),
    Edit(usize, PathBuf, Edits),
    Cover(usize, PathBuf, Option<PathBuf>),
    Downloads(bool),
    Import(Arc<Legacy>),
    UseLive,
}

pub enum Update {
    Scanned(Box<Library>),
    Edited(usize, Edits),
    Cover(usize),
}

pub fn run(change: Change, saving: Option<Sender<()>>) -> std::result::Result<Update, String> {
    let open = || -> Result<Store> {
        let root = dirs::data_local_dir()
            .ok_or("Local AppData is unavailable")?
            .join("Addedami Native");
        fs::create_dir_all(&root)?;
        Store::open(&root.join("library.sqlite3"))
    };
    let mut db = match open() {
        Ok(db) => db,
        Err(err) if matches!(change, Change::Refresh) => {
            let mut lib = library::scan(None);
            lib.issues.push(format!(
                "Could not open the native library. Changes cannot be saved. {err}"
            ));
            return Ok(Update::Scanned(Box::new(lib)));
        }
        Err(e) => return Err(e.to_string()),
    };
    if let Change::Edit(index, path, edits) = change {
        db.save_edit(&path, &edits).map_err(|e| e.to_string())?;
        return Ok(Update::Edited(index, edits));
    }
    if let Change::Cover(index, game, source) = change {
        db.set_cover(&game, source.as_deref())
            .map_err(|e| e.to_string())?;
        return Ok(Update::Cover(index));
    }
    db.change(change).map_err(|e| e.to_string())?;
    // Shutdown only waits for the transaction, never for filesystem discovery.
    drop(saving);
    Ok(Update::Scanned(Box::new(library::scan(Some(&mut db)))))
}

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(2))?;
        let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if !(0..=3).contains(&version) {
            return Err(format!("Unsupported library version {version}").into());
        }
        if version < 3 {
            let tx = db.transaction()?;
            if version == 0 {
                tx.execute_batch("
                    CREATE TABLE emulators (id TEXT PRIMARY KEY, path TEXT NOT NULL);
                    CREATE TABLE folders (emulator TEXT NOT NULL, id TEXT NOT NULL,
                        path TEXT NOT NULL, PRIMARY KEY(emulator,id));
                    CREATE TABLE edits (id TEXT PRIMARY KEY, title TEXT, favorite INTEGER, hidden INTEGER);
                    CREATE TABLE legacy (id INTEGER PRIMARY KEY CHECK(id=1), profile BLOB NOT NULL);
                    CREATE TABLE discs (id TEXT PRIMARY KEY, size INTEGER NOT NULL,
                        created INTEGER NOT NULL, modified INTEGER NOT NULL, system TEXT NOT NULL, code TEXT NOT NULL);
                ")?;
            }
            if version < 2 {
                tx.execute_batch("
                CREATE TABLE covers (id TEXT PRIMARY KEY, png BLOB NOT NULL);
                CREATE TABLE artwork_settings (id INTEGER PRIMARY KEY CHECK(id=1), downloads INTEGER NOT NULL);
                INSERT INTO artwork_settings VALUES (1,1);")?;
            }
            tx.execute_batch(
                "CREATE TABLE game_matches (id TEXT PRIMARY KEY,
                emulator TEXT NOT NULL, system TEXT NOT NULL);
                PRAGMA user_version=3;",
            )?;
            tx.commit()?;
        }
        Ok(Self(db))
    }

    pub fn artwork(&self) -> Result<(PathBuf, bool)> {
        let file = self.0.path().ok_or("Missing library location")?;
        let enabled = self.0.query_row(
            "SELECT downloads FROM artwork_settings WHERE id=1",
            [],
            |row| row.get(0),
        )?;
        Ok((PathBuf::from(file), enabled))
    }

    pub fn cover(&self, game: &Path) -> Option<Vec<u8>> {
        self.0
            .query_row(
                "SELECT png FROM covers WHERE id=? AND length(png)<=1048576",
                [key(game)],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn set_cover(&self, game: &Path, source: Option<&Path>) -> Result<()> {
        if let Some(path) = source {
            let png = crate::art::chosen_cover(path)
                .ok_or("Choose a valid PNG or JPEG up to 12 MB and 4096 pixels per side.")?;
            self.0.execute(
                "INSERT OR REPLACE INTO covers VALUES (?,?)",
                params![key(game), png],
            )?;
        } else {
            self.0
                .execute("DELETE FROM covers WHERE id=?", [key(game)])?;
        }
        Ok(())
    }

    pub fn sources(&self) -> Result<Sources> {
        let mut sources = Sources::default();
        let mut stmt = self.0.prepare("SELECT id,path FROM emulators")?;
        for row in stmt.query_map([], |r| {
            Ok((r.get(0)?, PathBuf::from(r.get::<_, String>(1)?)))
        })? {
            let (id, path) = row?;
            sources.executables.insert(id, path);
        }
        let mut stmt = self
            .0
            .prepare("SELECT emulator,path FROM folders ORDER BY emulator,id")?;
        for row in stmt.query_map([], |r| {
            Ok(Folder {
                emulator: r.get(0)?,
                path: PathBuf::from(r.get::<_, String>(1)?),
                recursive: true,
                removed: vec![],
            })
        })? {
            sources.folders.push(row?);
        }
        Ok(sources)
    }

    pub fn snapshot(&self) -> Result<Option<Legacy>> {
        let bytes: Option<Vec<u8>> = self
            .0
            .query_row("SELECT profile FROM legacy WHERE id=1", [], |r| r.get(0))
            .optional()?;
        Ok(bytes.map(|b| serde_json::from_slice(&b)).transpose()?)
    }

    pub fn matches(&self) -> Result<HashMap<String, GameMatch>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,emulator,system FROM game_matches")?;
        Ok(stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    GameMatch {
                        emulator: r.get(1)?,
                        system: r.get(2)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn edits(&self) -> Result<HashMap<String, Edits>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,title,favorite,hidden FROM edits")?;
        Ok(stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    Edits {
                        title: r.get(1)?,
                        favorite: r.get(2)?,
                        hidden: r.get(3)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_edit(&self, path: &Path, edit: &Edits) -> Result<()> {
        if edit.title.is_none() && edit.favorite.is_none() && edit.hidden.is_none() {
            self.0
                .execute("DELETE FROM edits WHERE id=?", [key(path)])?;
        } else {
            self.0.execute(
                "INSERT INTO edits VALUES (?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                title=excluded.title, favorite=excluded.favorite, hidden=excluded.hidden",
                params![key(path), edit.title, edit.favorite, edit.hidden],
            )?;
        }
        Ok(())
    }

    pub fn change(&mut self, change: Change) -> Result<()> {
        if matches!(change, Change::Refresh) {
            return Ok(());
        }
        let tx = self.0.transaction()?;
        match change {
            Change::Emulator(id, Some(path)) => {
                tx.execute(
                    "INSERT OR REPLACE INTO emulators VALUES (?,?)",
                    params![id, path.to_str().ok_or("Invalid path")?],
                )?;
            }
            Change::Emulator(id, None) => {
                tx.execute("DELETE FROM emulators WHERE id=?", [id])?;
            }
            Change::AddFolder(id, path) => {
                tx.execute(
                    "INSERT OR IGNORE INTO folders VALUES (?,?,?)",
                    params![id, key(&path), path.to_str().ok_or("Invalid path")?],
                )?;
            }
            Change::RemoveFolder(folder) => {
                tx.execute(
                    "DELETE FROM folders WHERE emulator=? AND id=?",
                    params![folder.emulator, key(&folder.path)],
                )?;
            }
            Change::Locate(folder, new) => {
                let old = key(&folder.path);
                let target = key(&new);
                if tx.execute(
                    "UPDATE folders SET id=?,path=? WHERE emulator=? AND id=?",
                    params![
                        target,
                        new.to_str().ok_or("Invalid path")?,
                        folder.emulator,
                        old
                    ],
                )? != 1
                {
                    return Err("The saved folder changed. Scan again.".into());
                }
                // Preserve relative paths. A conflict aborts the whole move, including the root.
                let prefix = format!("{}\\", old.trim_end_matches('\\'));
                let replacement = format!("{}\\", target.trim_end_matches('\\'));
                tx.execute("UPDATE edits SET id=?1 || substr(id,length(?2)+1) WHERE substr(id,1,length(?2))=?2",
                    params![replacement,prefix])?;
                tx.execute("UPDATE covers SET id=?1 || substr(id,length(?2)+1) WHERE substr(id,1,length(?2))=?2",
                    params![replacement,prefix])?;
                tx.execute("UPDATE game_matches SET id=?1 || substr(id,length(?2)+1) WHERE substr(id,1,length(?2))=?2",
                    params![replacement,prefix])?;
            }
            Change::Match(path, Some(choice)) => {
                tx.execute(
                    "INSERT OR REPLACE INTO game_matches VALUES (?,?,?)",
                    params![key(&path), choice.emulator, choice.system],
                )?;
            }
            Change::Match(path, None) => {
                tx.execute("DELETE FROM game_matches WHERE id=?", [key(&path)])?;
            }
            Change::Import(profile) => {
                tx.execute(
                    "INSERT INTO legacy VALUES (1,?)",
                    [serde_json::to_vec(profile.as_ref())?],
                )?;
            }
            Change::UseLive => {
                tx.execute("DELETE FROM legacy", [])?;
            }
            Change::Downloads(enabled) => {
                tx.execute(
                    "UPDATE artwork_settings SET downloads=? WHERE id=1",
                    [enabled],
                )?;
            }
            Change::Refresh | Change::Edit(..) | Change::Cover(..) => unreachable!(),
        }
        tx.commit()?;
        Ok(())
    }
}

pub struct GameMatch {
    pub emulator: String,
    pub system: String,
}

pub struct Disc {
    pub size: u64,
    pub created: u64,
    pub modified: u64,
    pub system: String,
    pub code: String,
}

impl Store {
    pub fn discs(&self) -> Result<HashMap<String, Disc>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,size,created,modified,system,code FROM discs")?;
        Ok(stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    Disc {
                        size: r.get(1)?,
                        created: r.get(2)?,
                        modified: r.get(3)?,
                        system: r.get(4)?,
                        code: r.get(5)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_discs(&mut self, changes: Vec<(String, Disc)>) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let tx = self.0.transaction()?;
        {
            let mut stmt = tx.prepare("INSERT OR REPLACE INTO discs VALUES (?,?,?,?,?,?)")?;
            for (id, disc) in changes {
                stmt.execute(params![
                    id,
                    disc.size,
                    disc.created,
                    disc.modified,
                    disc.system,
                    disc.code
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
