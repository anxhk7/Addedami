use crate::library::{self, Folder, Legacy, Library, Sources, key, options::LaunchSettings};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
mod recovery;
pub use recovery::BackupFile;
const VERSION: i64 = 13;
/// Maximum normalized cover PNG stored or read from SQLite (accommodates 540x720 RGBA PNGs).
const MAX_COVER_BYTES: usize = 4 * 1024 * 1024;
/// The brand color, used until the user picks another accent.
pub const NAVY: [u8; 3] = [0x10, 0x24, 0x40];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewLayout {
    #[default]
    Grid,
    Carousel,
}

impl ViewLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Carousel => "carousel",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "grid" => Some(Self::Grid),
            "carousel" => Some(Self::Carousel),
            _ => None,
        }
    }
}

/// The order of a view's games. Each source is itself sorted A to Z.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewSort {
    #[default]
    Name,
    Source,
    /// As the user arranged them.
    Own,
}

impl ViewSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Source => "source",
            Self::Own => "own",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "name" => Some(Self::Name),
            "source" => Some(Self::Source),
            "own" => Some(Self::Own),
            _ => None,
        }
    }
}

/// Whether the app uses dark, light, or Windows' own mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
    System,
}

/// How large covers are in Grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoverSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl CoverSize {
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }
}

/// Whose button names and symbols the controller prompts show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Buttons {
    /// Xbox for a Microsoft controller, neutral shapes for any other.
    #[default]
    Automatic,
    Xbox,
    PlayStation,
    Nintendo,
}

impl Buttons {
    pub const ALL: [Self; 4] = [
        Self::Automatic,
        Self::Xbox,
        Self::PlayStation,
        Self::Nintendo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Xbox => "Xbox",
            Self::PlayStation => "PlayStation",
            Self::Nintendo => "Nintendo",
        }
    }

    fn saved(self) -> Option<&'static str> {
        match self {
            Self::Automatic => None,
            Self::Xbox => Some("xbox"),
            Self::PlayStation => Some("playstation"),
            Self::Nintendo => Some("nintendo"),
        }
    }
}

/// What can be chosen for each view, or for the whole app.
pub enum ViewChoice {
    Layout(ViewLayout),
    Sort(ViewSort),
    Accent([u8; 3]),
    Appearance(Appearance),
    CoverSize(CoverSize),
    Buttons(Buttons),
}

pub const VIEWS: [&str; 3] = ["All games", "Favorites", "Hidden"];
pub const MAX_PAGE_NAME: usize = 40;
/// The icons a page can have, as saved and as shown.
pub const PAGE_ICONS: [(&str, &str); 8] = [
    ("library", "Library"),
    ("games", "Games"),
    ("apps", "Apps"),
    ("work", "Work"),
    ("star", "Star"),
    ("music", "Music"),
    ("film", "Film"),
    ("code", "Code"),
];

/// A sidebar tab the user made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub name: String,
    /// One of `PAGE_ICONS`.
    pub icon: &'static str,
}

/// The sidebar tabs Addedami makes itself.
fn built_in_views() -> impl Iterator<Item = &'static str> {
    VIEWS.into_iter().chain(crate::catalog::system_names())
}

/// The name as a page would save it, or why it can't. Tabs go by name, so no
/// two may share one. `current` is the name of a page being renamed.
pub fn page_name(
    name: &str,
    pages: &[Page],
    current: Option<&str>,
) -> std::result::Result<String, &'static str> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = name.to_lowercase();
    if name.is_empty() {
        Err("Enter a name.")
    } else if name.chars().count() > MAX_PAGE_NAME {
        Err("That name is too long.")
    } else if built_in_views().any(|view| view.to_lowercase() == lower) {
        Err("Addedami has its own tab with that name.")
    } else if pages
        .iter()
        .any(|page| Some(page.name.as_str()) != current && page.name.to_lowercase() == lower)
    {
        Err("You already have a page with that name.")
    } else {
        Ok(name)
    }
}

#[derive(Clone, Default)]
pub struct Edits {
    pub title: Option<String>,
    pub favorite: Option<bool>,
    pub hidden: Option<bool>,
    /// The page the game was moved to, instead of its console's or store's tab.
    pub page: Option<String>,
}

#[derive(Clone)]
pub enum PageChange {
    /// A new page, and the game that moves there with it.
    Add(Page, Option<(usize, PathBuf)>),
    /// The name of a page, and what it becomes.
    Edit(String, Page),
    Remove(String),
}

pub enum Change {
    Refresh,
    Backups,
    Backup,
    Restore(String),
    Emulator(String, Option<PathBuf>),
    AddFolder(String, PathBuf),
    AddPaths(Vec<PathBuf>),
    /// .exe or .lnk files, and whether they show with the games.
    AddPrograms(Vec<PathBuf>, bool),
    ProgramKind(PathBuf, bool),
    RemoveFile(PathBuf),
    /// Added files to forget, and games to hide because scans find them.
    Remove(Vec<PathBuf>, Vec<(usize, PathBuf, Edits)>),
    RemoveFolder(Folder),
    Locate(Folder, PathBuf),
    LocateFile(PathBuf, PathBuf),
    Match(PathBuf, Option<GameMatch>),
    Edit(usize, PathBuf, Edits),
    EditAll(Vec<(usize, PathBuf, Edits)>),
    Launch(usize, PathBuf, String, LaunchSettings),
    Cover(usize, PathBuf, Option<PathBuf>),
    CoverImage(usize, PathBuf, Vec<u8>),
    Downloads(bool),
    /// The `library::KINDS` to turn off; the rest are shown.
    Show(HashSet<&'static str>),
    Page(PageChange),
    /// A view and the keys of its games, in the order the user gave them.
    Arrange(String, Vec<String>),
    Import(Arc<Legacy>),
    UseLive,
}

pub enum Update {
    Backups(Vec<BackupFile>),
    Scanned(Box<Library>),
    Edited(usize, Edits),
    EditedAll(Vec<(usize, PathBuf, Edits)>),
    Launch(usize, LaunchSettings),
    Cover(usize),
    Shown(HashSet<&'static str>),
    Page(PageChange),
    Arranged(String, Vec<String>),
}

// While import paths are being checked, closing the window can cancel the
// operation. Once the worker claims the write, shutdown waits for it to finish.
pub struct PendingSave {
    checking: Arc<AtomicBool>,
    done: mpsc::Receiver<()>,
}

pub struct SaveGuard {
    checking: Arc<AtomicBool>,
    _done: mpsc::Sender<()>,
}

impl PendingSave {
    pub fn new(change: &Change) -> (Self, SaveGuard) {
        let checking = Arc::new(AtomicBool::new(matches!(
            change,
            Change::AddPaths(_) | Change::AddPrograms(..)
        )));
        let (tx, done) = mpsc::channel();
        (
            Self {
                checking: checking.clone(),
                done,
            },
            SaveGuard {
                checking,
                _done: tx,
            },
        )
    }

    pub fn finish(self) {
        if !self.checking.swap(false, Ordering::AcqRel) {
            let _ = self.done.recv();
        }
    }
}

// Each worker keeps its own reference to the disposable profile. A refresh or
// restore in the installed check must never fall back to the Windows profile.
#[derive(Clone)]
pub enum Location {
    User,
    Temporary(Arc<tempfile::TempDir>),
}

impl Location {
    pub fn root(&self) -> Option<PathBuf> {
        let base = match self {
            Self::User => dirs::data_local_dir()?,
            Self::Temporary(dir) => dir.path().to_owned(),
        };
        Some(base.join("Addedami Native"))
    }

    pub fn run(
        &self,
        change: Change,
        saving: Option<SaveGuard>,
    ) -> std::result::Result<Update, String> {
        let root = self.root().ok_or("Local AppData is unavailable")?;
        let profile = match self {
            Self::User => None,
            Self::Temporary(dir) => Some(dir.path().join("Addedami")),
        };
        run_at(&root, change, saving, profile.as_deref()).map_err(|e| e.to_string())
    }
}

fn run_at(
    root: &Path,
    change: Change,
    saving: Option<SaveGuard>,
    isolated: Option<&Path>,
) -> Result<Update> {
    let scan = |store: Option<&mut Store>| match isolated {
        Some(profile) => library::collect(profile, store, vec![], vec![]),
        None => library::scan(store),
    };
    let path = root.join("library.sqlite3");
    if matches!(change, Change::Backups) {
        return Ok(Update::Backups(recovery::list(root)?));
    }
    let restoring = matches!(change, Change::Restore(_));
    let first_run = matches!(change, Change::Refresh) && matches!(path.try_exists(), Ok(false));
    if let Change::Restore(name) = &change {
        recovery::restore(&path, name)?;
    }
    if matches!(change, Change::UseLive) {
        let profile = match isolated {
            Some(profile) => profile.to_owned(),
            None => dirs::data_dir()
                .ok_or("Windows AppData is unavailable")?
                .join("Addedami"),
        };
        validate_live(&profile)?;
    }
    // Shortcuts are read before the library opens, like checked paths.
    let programs = if let Change::AddPrograms(paths, game) = &change {
        let added = crate::config::without_media_dialogs(|| crate::shortcut::programs(paths))?;
        // Closing the window while a shortcut on a stalled drive is read cancels the add.
        if saving
            .as_ref()
            .is_some_and(|s| !s.checking.swap(false, Ordering::AcqRel))
        {
            return Err("Import cancelled.".into());
        }
        Some((added, *game))
    } else {
        None
    };
    let batch = if let Change::AddPaths(paths) = &change {
        Some(crate::config::without_media_dialogs(|| {
            checked_paths(paths, saving.as_ref(), Path::metadata)
        })?)
    } else {
        None
    };
    let mut db = match fs::create_dir_all(root)
        .map_err(Into::into)
        .and_then(|_| Store::open(&path))
    {
        Ok(db) => db,
        Err(err) if matches!(change, Change::Refresh) => {
            let mut lib = scan(None);
            lib.recovery_needed = true;
            lib.issues.push(format!(
                "Could not open the native library. Changes cannot be saved. {err}"
            ));
            return Ok(Update::Scanned(Box::new(lib)));
        }
        Err(e) => return Err(e),
    };
    if matches!(change, Change::Backup) {
        recovery::save(&db.0, "manual")?;
        return Ok(Update::Backups(recovery::list(root)?));
    }
    if let Change::Launch(index, path, target, settings) = change {
        db.save_launch(&path, &target, &settings)?;
        return Ok(Update::Launch(index, settings));
    }
    if let Change::Edit(index, path, edits) = change {
        db.save_edit(&path, &edits)?;
        return Ok(Update::Edited(index, edits));
    }
    if let Change::EditAll(edits) = change {
        let tx = db.0.transaction()?;
        save_edits(&tx, &edits)?;
        tx.commit()?;
        return Ok(Update::EditedAll(edits));
    }
    if let Change::Show(off) = change {
        db.save_kinds_off(&off)?;
        return Ok(Update::Shown(off));
    }
    if let Change::Page(change) = change {
        db.save_page(&change)?;
        return Ok(Update::Page(change));
    }
    if let Change::Arrange(view, games) = change {
        db.save_view_order(&view, &games)?;
        return Ok(Update::Arranged(view, games));
    }
    if let Change::Cover(index, game, source) = change {
        db.set_cover(&game, source.as_deref())?;
        return Ok(Update::Cover(index));
    }
    if let Change::CoverImage(index, game, png) = change {
        db.set_cover_png(&game, &png)?;
        return Ok(Update::Cover(index));
    }
    let forgotten: HashSet<_> = match &change {
        Change::Remove(files, _) => files.iter().map(|path| key(path)).collect(),
        _ => HashSet::new(),
    };
    let mut report = None;
    if let Some(((programs, skipped), game)) = programs {
        report = Some(db.add_programs(&programs, skipped, game)?);
    } else if let Some(batch) = batch {
        report = Some(db.add_paths(batch)?);
    } else if !restoring {
        db.change(change)?;
    }
    // The write is complete, so shutdown doesn't wait for the scan, except after
    // forgetting files: one that is found again still has to be hidden.
    let _saving = saving.filter(|_| !forgotten.is_empty());
    let mut lib = scan(Some(&mut db));
    // A forgotten file can also sit in a scanned folder, which finds it again.
    for game in &mut lib.games {
        if forgotten.contains(&key(&game.path)) && !game.hidden {
            let edits = Edits {
                hidden: Some(true),
                ..game.edits.clone()
            };
            db.save_edit(&game.path, &edits)?;
            game.apply(edits);
        }
    }
    lib.add_report = report;
    lib.first_run = first_run;
    lib.restored = restoring;
    Ok(Update::Scanned(Box::new(lib)))
}

// Layout and sort choices skip the library worker, so switching never waits
// for a scan or blocks play. One thread keeps the saves in order.
pub struct ViewSaver {
    queue: Option<mpsc::Sender<(String, ViewChoice)>>,
    failed: mpsc::Receiver<String>,
    worker: Option<thread::JoinHandle<()>>,
}

impl ViewSaver {
    pub fn new(location: Location) -> Self {
        let (queue, saves) = mpsc::channel::<(String, ViewChoice)>();
        let (report, failed) = mpsc::channel();
        let worker = thread::spawn(move || {
            while let Ok(first) = saves.recv() {
                // Everything queued meanwhile goes in one write: a library change
                // waiting for the lock times out behind many small writes in a row.
                let batch: Vec<_> = std::iter::once(first).chain(saves.try_iter()).collect();
                // Opened for each batch so a restore can replace the file between them.
                let saved = location
                    .root()
                    .ok_or_else(|| "Local AppData is unavailable".into())
                    .and_then(|root| {
                        fs::create_dir_all(&root)?;
                        Store::open(&root.join("library.sqlite3"))
                    })
                    .and_then(|db| {
                        let tx = db.0.unchecked_transaction()?;
                        for (view, choice) in batch {
                            let saved = match choice {
                                ViewChoice::Layout(layout) => db.save_view_layout(&view, layout),
                                ViewChoice::Sort(sort) => db.save_view_sort(&view, sort),
                                ViewChoice::Accent(accent) => db.save_accent(accent),
                                ViewChoice::Appearance(appearance) => {
                                    db.save_appearance(appearance)
                                }
                                ViewChoice::CoverSize(size) => db.save_cover_size(size),
                                ViewChoice::Buttons(buttons) => {
                                    db.save_setting("buttons", buttons.saved())
                                }
                            };
                            if let Err(err) = saved {
                                let _ = report.send(err.to_string());
                            }
                        }
                        tx.commit()?;
                        Ok(())
                    });
                if let Err(err) = saved {
                    let _ = report.send(err.to_string());
                }
            }
        });
        Self {
            queue: Some(queue),
            failed,
            worker: Some(worker),
        }
    }

    pub fn save(&self, view: &str, choice: ViewChoice) {
        if let Some(queue) = &self.queue {
            let _ = queue.send((view.into(), choice));
        }
    }

    pub fn failure(&self) -> Option<String> {
        self.failed.try_recv().ok()
    }
}

// Closing the window waits for queued choices instead of dropping them.
impl Drop for ViewSaver {
    fn drop(&mut self) {
        self.queue = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub struct Store(Connection);

/// Read on its own, so the window opens in the right color before the scan.
pub fn saved_accent(location: &Location) -> [u8; 3] {
    let path = location.root().map(|root| root.join("library.sqlite3"));
    path.and_then(|path| Store::reader(&path).ok()?.accent().ok()?)
        .unwrap_or(NAVY)
}

pub fn saved_appearance(location: &Location) -> Appearance {
    let path = location.root().map(|root| root.join("library.sqlite3"));
    path.and_then(|path| Store::reader(&path).ok()?.appearance().ok()?)
        .unwrap_or_default()
}

pub fn saved_cover_size(location: &Location) -> CoverSize {
    let path = location.root().map(|root| root.join("library.sqlite3"));
    path.and_then(|path| Store::reader(&path).ok()?.cover_size().ok())
        .unwrap_or_default()
}

pub fn saved_buttons(location: &Location) -> Buttons {
    let path = location.root().map(|root| root.join("library.sqlite3"));
    let saved = path.and_then(|path| Store::reader(&path).ok()?.setting("buttons").ok()?);
    // Anything unknown, as from a newer version, falls back to Automatic.
    (Buttons::ALL.into_iter())
        .find(|buttons| buttons.saved().is_some() && buttons.saved() == saved.as_deref())
        .unwrap_or_default()
}

fn validate_launch(target: &str, settings: &LaunchSettings) -> Result<()> {
    let id = if target.starts_with("retroarch:") {
        "retroarch"
    } else {
        target
    };
    let emulator = crate::catalog::EMULATORS
        .iter()
        .find(|e| e.id == id)
        .ok_or("Unknown emulator")?;
    settings.flags(emulator)?;
    Ok(())
}

fn save_edit(db: &Connection, path: &Path, edit: &Edits) -> Result<()> {
    if edit.title.is_none()
        && edit.favorite.is_none()
        && edit.hidden.is_none()
        && edit.page.is_none()
    {
        db.execute("DELETE FROM edits WHERE id=?", [key(path)])?;
    } else {
        db.execute(
            "INSERT INTO edits VALUES (?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
            title=excluded.title, favorite=excluded.favorite, hidden=excluded.hidden,
            page=excluded.page",
            params![key(path), edit.title, edit.favorite, edit.hidden, edit.page],
        )?;
    }
    Ok(())
}

fn save_edits(db: &Connection, edits: &[(usize, PathBuf, Edits)]) -> Result<()> {
    for (_, path, edit) in edits {
        save_edit(db, path, edit)?;
    }
    Ok(())
}

fn forget(db: &Connection, path: &Path) -> Result<()> {
    db.execute("DELETE FROM game_files WHERE id=?", [key(path)])?;
    db.execute("DELETE FROM programs WHERE id=?", [key(path)])?;
    Ok(())
}

struct CheckedPaths<'a> {
    valid: Vec<(&'a Path, bool)>,
    skipped: usize,
}

fn checked_paths<'a>(
    paths: &'a [PathBuf],
    saving: Option<&SaveGuard>,
    metadata: impl Fn(&Path) -> std::io::Result<fs::Metadata>,
) -> Result<CheckedPaths<'a>> {
    let mut valid = Vec::new();
    for path in paths {
        if saving.is_some_and(|s| !s.checking.load(Ordering::Acquire)) {
            return Err("Import cancelled.".into());
        }
        if !path.is_absolute() || path.to_str().is_none() {
            continue;
        }
        if let Ok(meta) = metadata(path)
            && (meta.is_dir()
                || (meta.is_file()
                    && library::supported_file(path)
                    && !library::is_bios(path, meta.len())))
        {
            valid.push((path.as_path(), meta.is_dir()));
        }
    }
    if valid.is_empty() {
        return Err("Choose supported game files or folders that are available on disk.".into());
    }
    if saving.is_some_and(|s| !s.checking.swap(false, Ordering::AcqRel)) {
        return Err("Import cancelled.".into());
    }
    Ok(CheckedPaths {
        skipped: paths.len() - valid.len(),
        valid,
    })
}

fn validate_live(profile: &Path) -> Result<()> {
    let mut issues = Vec::new();
    Legacy::read(profile, &mut issues);
    if let Some(issue) = issues.first() {
        return Err(format!("Kept the snapshot. Could not read 0.3.0 data. {issue}").into());
    }
    Ok(())
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::initialize(Connection::open(path)?, true)
    }

    pub fn reader(path: &Path) -> Result<Self> {
        Ok(Self(Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?))
    }

    fn initialize(mut db: Connection, live: bool) -> Result<Self> {
        db.busy_timeout(Duration::from_secs(2))?;
        // A transaction that reads, then writes, fails at once with "database
        // is locked" if another connection started writing in between.
        db.set_transaction_behavior(TransactionBehavior::Immediate);
        let version = |db: &Connection| -> Result<i64> {
            let version = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
            if !(0..=VERSION).contains(&version) {
                return Err(format!("Unsupported library version {version}").into());
            }
            Ok(version)
        };
        if version(&db)? == VERSION {
            return Ok(Self(db));
        }
        // Another thread can create or upgrade the library first, so the version
        // is read again once no one else can write. An upgrade keeps the lock
        // while it saves a backup, which takes longer the larger the library.
        db.busy_timeout(Duration::from_secs(60))?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version = version(&tx)?;
        if version == 0
            && tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                r.get::<_, bool>(0)
            })?
        {
            return Err("Unrecognized native library. The file was left unchanged.".into());
        }
        if version < VERSION {
            if live && version > 0 {
                // SQLite can't copy from the connection that holds the lock.
                let path = tx.path().ok_or("No database path")?;
                recovery::save(&Self::reader(Path::new(path))?.0, "before-upgrade")?;
            }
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
            if version < 3 {
                tx.execute_batch(
                    "CREATE TABLE game_matches (id TEXT PRIMARY KEY,
                    emulator TEXT NOT NULL, system TEXT NOT NULL);",
                )?;
            }
            if version < 4 {
                tx.execute_batch(
                    "CREATE TABLE game_files (id TEXT PRIMARY KEY, path TEXT NOT NULL);",
                )?;
            }
            if version < 5 {
                tx.execute_batch(
                    "CREATE TABLE launch_settings (id TEXT NOT NULL, emulator TEXT NOT NULL,
                     settings TEXT NOT NULL, PRIMARY KEY(id, emulator));",
                )?;
            }
            if version < 6 {
                tx.execute_batch(
                    "CREATE TABLE view_layouts (view TEXT PRIMARY KEY, layout TEXT NOT NULL);",
                )?;
            }
            if version < 7 {
                tx.execute_batch(
                    "CREATE TABLE programs (id TEXT PRIMARY KEY, path TEXT NOT NULL,
                     target TEXT NOT NULL, arguments TEXT NOT NULL, start_in TEXT,
                     game INTEGER NOT NULL);",
                )?;
            }
            if version < 8 {
                tx.execute_batch("CREATE TABLE kinds_off (id TEXT PRIMARY KEY);")?;
            }
            if version < 9 {
                tx.execute_batch(
                    "CREATE TABLE pages (name TEXT PRIMARY KEY);
                     ALTER TABLE edits ADD COLUMN page TEXT;",
                )?;
            }
            if version < 10 {
                tx.execute_batch(
                    "ALTER TABLE pages ADD COLUMN icon TEXT NOT NULL DEFAULT 'library';",
                )?;
            }
            if version < 11 {
                tx.execute_batch(
                    "CREATE TABLE view_sorts (view TEXT PRIMARY KEY, sort TEXT NOT NULL);",
                )?;
            }
            if version < 12 {
                tx.execute_batch(
                    "CREATE TABLE view_orders (view TEXT NOT NULL, id TEXT NOT NULL,
                     position INTEGER NOT NULL, PRIMARY KEY(view,id));",
                )?;
            }
            tx.execute_batch("CREATE TABLE settings (id TEXT PRIMARY KEY, value TEXT NOT NULL);")?;
            tx.pragma_update(None, "user_version", VERSION)?;
        }
        tx.commit()?;
        db.busy_timeout(Duration::from_secs(2))?;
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
                "SELECT png FROM covers WHERE id=?1 AND length(png)<=?2",
                params![key(game), MAX_COVER_BYTES as i64],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn set_cover_png(&self, game: &Path, png: &[u8]) -> Result<()> {
        if png.len() > MAX_COVER_BYTES {
            return Err("The chosen cover image is too large to save.".into());
        }
        self.0.execute(
            "INSERT OR REPLACE INTO covers VALUES (?,?)",
            params![key(game), png],
        )?;
        Ok(())
    }

    pub fn set_cover(&self, game: &Path, source: Option<&Path>) -> Result<()> {
        if let Some(path) = source {
            let png = crate::art::chosen_cover(path)
                .ok_or("Choose a valid PNG or JPEG up to 12 MB and 4096 pixels per side.")?;
            self.set_cover_png(game, &png)?;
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
        let mut stmt = self.0.prepare("SELECT path FROM game_files ORDER BY id")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let Ok(value) = row.get::<_, String>(0) else {
                sources
                    .warnings
                    .push("Skipped an unreadable saved game path.".into());
                continue;
            };
            let path = PathBuf::from(value);
            if !library::supported_file(&path) {
                sources.warnings.push(format!(
                    "Skipped unsupported saved game file. {}",
                    path.display()
                ));
                continue;
            }
            sources.files.push(path);
        }
        let mut stmt = self
            .0
            .prepare("SELECT path,target,arguments,start_in,game FROM programs ORDER BY id")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let read = || -> rusqlite::Result<_> {
                Ok((
                    PathBuf::from(row.get::<_, String>(0)?),
                    library::Program {
                        target: PathBuf::from(row.get::<_, String>(1)?),
                        arguments: row.get(2)?,
                        start_in: row.get::<_, Option<String>>(3)?.map(PathBuf::from),
                    },
                    row.get::<_, bool>(4)?,
                ))
            };
            match read() {
                Ok((path, program, game))
                    if library::program_file(&path)
                        && program.target.is_absolute()
                        && program.start_in.as_deref().is_none_or(Path::is_absolute) =>
                {
                    sources.programs.push(library::SavedProgram {
                        path,
                        program: Arc::new(program),
                        game,
                    });
                }
                _ => sources
                    .warnings
                    .push("Skipped an unreadable saved program.".into()),
            }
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

    pub fn kinds_off(&self) -> Result<HashSet<&'static str>> {
        let mut stmt = self.0.prepare("SELECT id FROM kinds_off")?;
        let saved = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<HashSet<String>>>()?;
        Ok(library::KINDS
            .iter()
            .map(|&(id, _)| id)
            .filter(|&id| saved.contains(id))
            .collect())
    }

    pub fn save_kinds_off(&mut self, off: &HashSet<&'static str>) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute("DELETE FROM kinds_off", [])?;
        for id in off {
            tx.execute("INSERT INTO kinds_off VALUES (?)", [id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn pages(&self) -> Result<Vec<Page>> {
        let mut stmt = self.0.prepare("SELECT name,icon FROM pages")?;
        let mut pages = stmt
            .query_map([], |r| {
                let saved: String = r.get(1)?;
                let mut icons = PAGE_ICONS.iter().map(|&(id, _)| id);
                Ok(Page {
                    name: r.get(0)?,
                    icon: icons.find(|id| *id == saved).unwrap_or(PAGE_ICONS[0].0),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        pages.sort_by_key(|page| page.name.to_lowercase());
        Ok(pages)
    }

    pub fn save_page(&mut self, change: &PageChange) -> Result<()> {
        let pages = self.pages()?;
        let tx = self.0.transaction()?;
        match change {
            PageChange::Add(page, game) => {
                let name = &page_name(&page.name, &pages, None)?;
                tx.execute("INSERT INTO pages VALUES (?,?)", params![name, page.icon])?;
                if let Some((_, path)) = game {
                    tx.execute(
                        "INSERT INTO edits (id,page) VALUES (?,?)
                         ON CONFLICT(id) DO UPDATE SET page=excluded.page",
                        params![key(path), name],
                    )?;
                }
            }
            PageChange::Edit(old, page) => {
                let new = &page_name(&page.name, &pages, Some(old))?;
                let saved = tx.execute(
                    "UPDATE pages SET name=?, icon=? WHERE name=?",
                    params![new, page.icon, old],
                )?;
                if saved != 1 {
                    return Err("The page is no longer saved. Scan again.".into());
                }
                tx.execute("UPDATE edits SET page=? WHERE page=?", [new, old])?;
                tx.execute("UPDATE view_layouts SET view=? WHERE view=?", [new, old])?;
                tx.execute("UPDATE view_sorts SET view=? WHERE view=?", [new, old])?;
                tx.execute("UPDATE view_orders SET view=? WHERE view=?", [new, old])?;
            }
            PageChange::Remove(name) => {
                tx.execute("DELETE FROM pages WHERE name=?", [name])?;
                tx.execute("UPDATE edits SET page=NULL WHERE page=?", [name])?;
                tx.execute(
                    "DELETE FROM edits WHERE title IS NULL AND favorite IS NULL
                     AND hidden IS NULL AND page IS NULL",
                    [],
                )?;
                tx.execute("DELETE FROM view_layouts WHERE view=?", [name])?;
                tx.execute("DELETE FROM view_sorts WHERE view=?", [name])?;
                tx.execute("DELETE FROM view_orders WHERE view=?", [name])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn valid_view(&self, name: &str) -> Result<bool> {
        Ok(built_in_views().any(|view| view == name)
            || self.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM pages WHERE name=?)",
                [name],
                |r| r.get(0),
            )?)
    }

    pub fn view_layouts(&self) -> Result<HashMap<String, ViewLayout>> {
        self.view_choices("SELECT view,layout FROM view_layouts", ViewLayout::parse)
    }

    pub fn view_sorts(&self) -> Result<HashMap<String, ViewSort>> {
        self.view_choices("SELECT view,sort FROM view_sorts", ViewSort::parse)
    }

    /// The keys of the games in each view the user arranged, in order.
    pub fn view_orders(&self) -> Result<HashMap<String, Vec<String>>> {
        let mut orders = HashMap::<String, Vec<String>>::new();
        let mut stmt = self
            .0
            .prepare("SELECT view,id FROM view_orders ORDER BY view,position")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for row in rows {
            let (view, id) = row?;
            orders.entry(view).or_default().push(id);
        }
        Ok(orders)
    }

    fn save_view_order(&mut self, view: &str, games: &[String]) -> Result<()> {
        if !self.valid_view(view)? {
            return Err("Unknown view".into());
        }
        let tx = self.0.transaction()?;
        tx.execute("DELETE FROM view_orders WHERE view=?", [view])?;
        {
            let mut insert = tx.prepare("INSERT OR IGNORE INTO view_orders VALUES (?,?,?)")?;
            for (position, id) in games.iter().enumerate() {
                insert.execute(params![view, id, position as i64])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// None unless the user picked one.
    pub fn accent(&self) -> Result<Option<[u8; 3]>> {
        let saved: Option<String> = self
            .0
            .query_row("SELECT value FROM settings WHERE id='accent'", [], |r| {
                r.get(0)
            })
            .optional()?;
        let hex = saved.as_deref().and_then(|saved| saved.strip_prefix('#'));
        let hex = hex.filter(|hex| hex.len() == 6);
        Ok(hex
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .map(|value| {
                let [_, r, g, b] = value.to_be_bytes();
                [r, g, b]
            }))
    }

    pub fn save_accent(&self, accent: [u8; 3]) -> Result<()> {
        if accent == NAVY {
            self.0
                .execute("DELETE FROM settings WHERE id='accent'", [])?;
        } else {
            let [r, g, b] = accent;
            self.0.execute(
                "INSERT OR REPLACE INTO settings VALUES ('accent',?)",
                [format!("#{r:02x}{g:02x}{b:02x}")],
            )?;
        }
        Ok(())
    }

    pub fn appearance(&self) -> Result<Option<Appearance>> {
        let saved: Option<String> = self
            .0
            .query_row(
                "SELECT value FROM settings WHERE id='appearance'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match saved.as_deref() {
            Some("light") => Some(Appearance::Light),
            Some("system") => Some(Appearance::System),
            _ => None,
        })
    }

    pub fn save_appearance(&self, appearance: Appearance) -> Result<()> {
        let value = match appearance {
            Appearance::Dark => None,
            Appearance::Light => Some("light"),
            Appearance::System => Some("system"),
        };
        if let Some(value) = value {
            self.0.execute(
                "INSERT OR REPLACE INTO settings VALUES ('appearance',?)",
                [value],
            )?;
        } else {
            self.0
                .execute("DELETE FROM settings WHERE id='appearance'", [])?;
        }
        Ok(())
    }

    fn setting(&self, id: &str) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row("SELECT value FROM settings WHERE id=?", [id], |r| r.get(0))
            .optional()?)
    }

    /// Saves a choice; `None` is the default, kept by saving nothing.
    fn save_setting(&self, id: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self
                .0
                .execute("INSERT OR REPLACE INTO settings VALUES (?,?)", [id, value]),
            None => self.0.execute("DELETE FROM settings WHERE id=?", [id]),
        }?;
        Ok(())
    }

    pub fn cover_size(&self) -> Result<CoverSize> {
        Ok(match self.setting("cover_size")?.as_deref() {
            Some("small") => CoverSize::Small,
            Some("large") => CoverSize::Large,
            _ => CoverSize::Medium,
        })
    }

    pub fn save_cover_size(&self, size: CoverSize) -> Result<()> {
        let value = match size {
            CoverSize::Small => Some("small"),
            CoverSize::Medium => None,
            CoverSize::Large => Some("large"),
        };
        self.save_setting("cover_size", value)
    }

    /// The views that don't use the default.
    fn view_choices<T: Default + PartialEq>(
        &self,
        sql: &str,
        parse: fn(&str) -> Option<T>,
    ) -> Result<HashMap<String, T>> {
        let mut choices = HashMap::new();
        let mut stmt = self.0.prepare(sql)?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let (Ok(view), Ok(saved)) = (row.get::<_, String>(0), row.get::<_, String>(1)) else {
                continue;
            };
            if let Some(choice) = parse(&saved)
                && choice != T::default()
                && self.valid_view(&view)?
            {
                choices.insert(view, choice);
            }
        }
        Ok(choices)
    }

    pub fn save_view_layout(&self, view: &str, layout: ViewLayout) -> Result<()> {
        let saved = (layout != ViewLayout::default()).then(|| layout.as_str());
        self.save_view_choice("view_layouts", view, saved)
    }

    pub fn save_view_sort(&self, view: &str, sort: ViewSort) -> Result<()> {
        let saved = (sort != ViewSort::default()).then(|| sort.as_str());
        self.save_view_choice("view_sorts", view, saved)
    }

    fn save_view_choice(&self, table: &str, view: &str, choice: Option<&str>) -> Result<()> {
        if !self.valid_view(view)? {
            return Err("Unknown view".into());
        }
        if let Some(choice) = choice {
            self.0.execute(
                &format!("INSERT OR REPLACE INTO {table} VALUES (?,?)"),
                [view, choice],
            )?;
        } else {
            self.0
                .execute(&format!("DELETE FROM {table} WHERE view=?"), [view])?;
        }
        Ok(())
    }

    pub fn launch_settings(
        &self,
        warnings: &mut Vec<String>,
    ) -> Result<HashMap<String, HashMap<String, LaunchSettings>>> {
        let mut saved = HashMap::new();
        let mut statement = self
            .0
            .prepare("SELECT id,emulator,settings FROM launch_settings")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let (Ok(id), Ok(target), Ok(json)) = (
                row.get::<_, String>(0),
                row.get::<_, String>(1),
                row.get::<_, String>(2),
            ) else {
                warnings.push("Skipped unreadable launch settings.".into());
                continue;
            };
            match serde_json::from_str::<LaunchSettings>(&json) {
                Ok(settings) if validate_launch(&target, &settings).is_ok() => {
                    saved
                        .entry(id)
                        .or_insert_with(HashMap::new)
                        .insert(target, settings);
                }
                _ => warnings.push(format!(
                    "Skipped invalid launch settings for {id} ({target})."
                )),
            }
        }
        Ok(saved)
    }

    pub fn save_launch(&self, path: &Path, target: &str, settings: &LaunchSettings) -> Result<()> {
        validate_launch(target, settings)?;
        if *settings == LaunchSettings::default() {
            self.0.execute(
                "DELETE FROM launch_settings WHERE id=? AND emulator=?",
                params![key(path), target],
            )?;
        } else {
            self.0.execute(
                "INSERT OR REPLACE INTO launch_settings VALUES (?,?,?)",
                params![key(path), target, serde_json::to_string(settings)?],
            )?;
        }
        Ok(())
    }

    pub fn edits(&self) -> Result<HashMap<String, Edits>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,title,favorite,hidden,page FROM edits")?;
        Ok(stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    Edits {
                        title: r.get(1)?,
                        favorite: r.get(2)?,
                        hidden: r.get(3)?,
                        page: r.get(4)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_edit(&self, path: &Path, edit: &Edits) -> Result<()> {
        save_edit(&self.0, path, edit)
    }

    fn add_paths(&mut self, batch: CheckedPaths<'_>) -> Result<String> {
        let CheckedPaths { valid, skipped } = batch;
        let count = valid.len();
        let tx = self.0.transaction()?;
        let mut folders = 0;
        let mut files = 0;
        for (path, folder) in valid {
            let id = key(path);
            let path = path.to_str().ok_or("Invalid path")?;
            if folder {
                folders += tx.execute(
                    "INSERT OR IGNORE INTO folders VALUES (?,?,?)",
                    params![library::MIXED, id, path],
                )?;
            } else {
                files += tx.execute(
                    "INSERT OR IGNORE INTO game_files VALUES (?,?)",
                    params![id, path],
                )?;
            }
        }
        tx.commit()?;
        let known = count - files - folders;
        let mut notes = Vec::new();
        if files > 0 {
            notes.push(if files == 1 {
                "Saved 1 file path.".into()
            } else {
                format!("Saved {files} file paths.")
            });
        }
        if folders > 0 {
            notes.push(if folders == 1 {
                "Saved 1 folder.".into()
            } else {
                format!("Saved {folders} folders.")
            });
        }
        if known > 0 {
            notes.push(format!("{known} already saved."));
        }
        if skipped > 0 {
            notes.push(format!("Skipped {skipped} unsupported or unavailable."));
        }
        Ok(notes.join(" "))
    }

    fn add_programs(
        &mut self,
        programs: &[(PathBuf, library::Program)],
        skipped: Vec<String>,
        game: bool,
    ) -> Result<String> {
        let tx = self.0.transaction()?;
        let mut added = 0;
        for (path, program) in programs {
            let known: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM programs WHERE id=?)",
                [key(path)],
                |r| r.get(0),
            )?;
            added += usize::from(!known);
            // Adding a shortcut again picks up its changes and the new choice.
            tx.execute(
                "INSERT INTO programs VALUES (?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                 path=excluded.path, target=excluded.target, arguments=excluded.arguments,
                 start_in=excluded.start_in, game=excluded.game",
                params![
                    key(path),
                    path.to_str().ok_or("Invalid path")?,
                    program.target.to_str().ok_or("Invalid path")?,
                    program.arguments,
                    program
                        .start_in
                        .as_deref()
                        .map(|p| p.to_str().ok_or("Invalid path"))
                        .transpose()?,
                    game
                ],
            )?;
        }
        tx.commit()?;
        let mut notes = vec![];
        if added > 0 {
            notes.push(match added {
                1 => "Saved 1 program.".to_string(),
                n => format!("Saved {n} programs."),
            });
        }
        match programs.len() - added {
            0 => {}
            1 => notes.push("Updated 1 saved program.".into()),
            n => notes.push(format!("Updated {n} saved programs.")),
        }
        notes.extend(skipped);
        Ok(notes.join(" "))
    }

    pub fn change(&mut self, change: Change) -> Result<()> {
        match &change {
            Change::Refresh => return Ok(()),
            Change::Import(profile) => {
                profile.validate()?;
                recovery::save(&self.0, "before-import")?;
            }
            Change::UseLive => {
                recovery::save(&self.0, "before-live")?;
            }
            Change::Locate(..) | Change::LocateFile(..) => {
                recovery::save(&self.0, "before-move")?;
            }
            _ => {}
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
            Change::RemoveFile(path) => forget(&tx, &path)?,
            Change::Remove(files, hide) => {
                for path in &files {
                    forget(&tx, path)?;
                }
                save_edits(&tx, &hide)?;
            }
            Change::ProgramKind(path, game) => {
                if tx.execute(
                    "UPDATE programs SET game=? WHERE id=?",
                    params![game, key(&path)],
                )? != 1
                {
                    return Err("The program is no longer saved. Scan again.".into());
                }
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
                tx.execute(
                    "UPDATE launch_settings SET id=?1 || substr(id,length(?2)+1)
                     WHERE substr(id,1,length(?2))=?2",
                    params![replacement, prefix],
                )?;
                // Only a position is at stake, so here a conflict doesn't abort.
                tx.execute(
                    "UPDATE OR REPLACE view_orders SET id=?1 || substr(id,length(?2)+1)
                     WHERE substr(id,1,length(?2))=?2",
                    params![replacement, prefix],
                )?;
                // Unicode lowercasing can expand a character. Slice the display
                // path using the original prefix, independently of the lookup key.
                let original = folder
                    .path
                    .to_str()
                    .ok_or("Invalid path")?
                    .trim_end_matches(['\\', '/']);
                let destination = new
                    .to_str()
                    .ok_or("Invalid path")?
                    .trim_end_matches(['\\', '/']);
                tx.execute(
                    "UPDATE game_files SET id=?1 || substr(id,length(?2)+1),
                    path=?3 || substr(path,length(?4)+1) WHERE substr(id,1,length(?2))=?2",
                    params![replacement, prefix, destination, original],
                )?;
            }
            Change::LocateFile(old, new) => {
                if !new.is_absolute() || !new.is_file() {
                    return Err("Choose a file that is available on disk.".into());
                }
                let new_str = new.to_str().ok_or("Invalid path")?;
                let old_id = key(&old);
                let new_id = key(&new);
                let program: Option<(String, Option<String>)> = tx
                    .query_row(
                        "SELECT target, start_in FROM programs WHERE id=?",
                        [&old_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let game_file = program.is_none()
                    && tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM game_files WHERE id=?)",
                        [&old_id],
                        |r| r.get(0),
                    )?;
                if program.is_none() && !game_file {
                    return Err("The saved file changed. Scan again.".into());
                }
                if program.is_some() {
                    if !library::program_file(&new)
                        || !new
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                    {
                        return Err("Choose a program (.exe).".into());
                    }
                } else if !library::supported_file(&new) {
                    return Err("Choose a supported game file.".into());
                }
                let duplicate: bool = new_id != old_id
                    && tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM programs WHERE id=?1)
                         OR EXISTS(SELECT 1 FROM game_files WHERE id=?1)",
                        [&new_id],
                        |r| r.get(0),
                    )?;
                if duplicate {
                    return Err("That file is already in your library.".into());
                }
                if let Some((old_target, old_start_in)) = program {
                    let old_folder = Path::new(&old_target)
                        .parent()
                        .map(|p| key(p).trim_end_matches('\\').to_owned());
                    let start_in = old_start_in.filter(|dir| {
                        let path = Path::new(dir);
                        let dir_key = key(path);
                        old_folder.as_deref() != Some(dir_key.trim_end_matches('\\'))
                            && path.is_dir()
                    });
                    tx.execute(
                        "UPDATE programs SET id=?, path=?, target=?, start_in=? WHERE id=?",
                        params![new_id, new_str, new_str, start_in, old_id],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE game_files SET id=?, path=? WHERE id=?",
                        params![new_id, new_str, old_id],
                    )?;
                }
                if new_id != old_id {
                    for table in [
                        "edits",
                        "covers",
                        "game_matches",
                        "launch_settings",
                        "view_orders",
                    ] {
                        tx.execute(
                            &format!("UPDATE OR REPLACE {table} SET id=?1 WHERE id=?2"),
                            params![new_id, old_id],
                        )?;
                    }
                }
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
            Change::Backups
            | Change::AddPaths(_)
            | Change::AddPrograms(..)
            | Change::Backup
            | Change::Restore(..)
            | Change::Refresh
            | Change::Show(_)
            | Change::Page(_)
            | Change::Arrange(..)
            | Change::Edit(..)
            | Change::EditAll(_)
            | Change::Launch(..)
            | Change::Cover(..)
            | Change::CoverImage(..) => unreachable!(),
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

#[cfg(test)]
mod shutdown_tests {
    use super::*;

    #[test]
    fn close_during_blocked_metadata_cancels_before_the_write() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("Game.gba");
        fs::write(&game, []).unwrap();
        let paths = vec![game];
        let (pending, guard) = PendingSave::new(&Change::AddPaths(paths.clone()));
        let (entered, checking) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let result = checked_paths(&paths, Some(&guard), |path| {
                entered.send(()).unwrap();
                blocked.recv_timeout(Duration::from_secs(5)).unwrap();
                path.metadata()
            });
            assert!(result.is_err());
        });
        checking.recv_timeout(Duration::from_secs(5)).unwrap();
        pending.finish();
        release.send(()).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn closing_waits_until_a_removed_file_found_again_is_hidden() {
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let location = Location::Temporary(dir.clone());
        let exe = dir.path().join("mGBA.exe");
        let roms = dir.path().join("roms");
        let game = roms.join("Game.gba");
        fs::create_dir(&roms).unwrap();
        fs::write(&exe, []).unwrap();
        fs::write(&game, []).unwrap();
        for change in [
            Change::Emulator("mgba".into(), Some(exe)),
            Change::AddPaths(vec![game.clone()]),
            Change::AddFolder("mgba".into(), roms),
        ] {
            location.run(change, None).unwrap();
        }
        let change = Change::Remove(vec![game.clone()], vec![]);
        let (pending, guard) = PendingSave::new(&change);
        let worker = {
            let location = location.clone();
            thread::spawn(move || location.run(change, Some(guard)).map(|_| ()))
        };
        pending.finish();
        let path = location.root().unwrap().join("library.sqlite3");
        let edits = Store::reader(&path).unwrap().edits().unwrap();
        assert_eq!(edits[&key(&game)].hidden, Some(true));
        worker.join().unwrap().unwrap();
    }

    #[test]
    fn validated_import_waits_for_commit() {
        let dir = tempfile::tempdir().unwrap();
        let paths = vec![dir.path().to_path_buf()];
        let (pending, guard) = PendingSave::new(&Change::AddPaths(paths.clone()));
        let batch = checked_paths(&paths, Some(&guard), Path::metadata).unwrap();
        assert!(!pending.checking.load(Ordering::Acquire));
        assert!(matches!(
            pending.done.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        let mut db = Store::open(&dir.path().join("library.sqlite3")).unwrap();
        db.add_paths(batch).unwrap();
        drop(guard);
        pending.finish();
        assert_eq!(db.sources().unwrap().folders.len(), 1);
    }
}
