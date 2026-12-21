use crate::{
    catalog::{self, EMULATORS, Emulator},
    config, epic, gog, microsoft, ports, retroarch, riot, steam,
    store::{Disc, Edits, GameMatch, Store},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub struct Sources {
    pub executables: HashMap<String, PathBuf>,
    pub folders: Vec<Folder>,
    pub files: Vec<PathBuf>,
    pub programs: Vec<SavedProgram>,
    pub warnings: Vec<String>,
}

/// What Play starts for an added program, read from the .exe or .lnk when it
/// was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub target: PathBuf,
    pub arguments: String,
    pub start_in: Option<PathBuf>,
}

#[derive(Clone)]
pub struct SavedProgram {
    /// The .exe or .lnk the user added. Edits and covers are keyed by it.
    pub path: PathBuf,
    pub program: Arc<Program>,
    /// Shown under PC with the games, or under Programs on its own.
    pub game: bool,
}

pub fn program_file(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("exe") || x.eq_ignore_ascii_case("lnk"))
}

pub fn supported_file(path: &Path) -> bool {
    path.is_absolute()
        && (catalog::archive(path)
            || EMULATORS.iter().any(|emu| {
                emu.systems
                    .iter()
                    .any(|system| catalog::accepts(system, path))
            }))
}

pub fn is_bios(path: &Path, size: u64) -> bool {
    matches!(size, 524288 | 4194304)
        && path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("bin"))
        && catalog::accepts("ps1", path)
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Folder {
    pub emulator: String,
    pub path: PathBuf,
    pub recursive: bool,
    #[serde(default)]
    pub removed: Vec<PathBuf>,
}

#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Entry {
    #[serde(skip)]
    archive: Option<archive::Member>,
    pub emulator: String,
    pub target: PathBuf,
    name: String,
    system: String,
    id: String,
    cover: String,
    icon: String,
    hidden: bool,
    favorite: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Legacy {
    #[serde(skip)]
    pub skipped: usize,
    pub executables: HashMap<String, PathBuf>,
    pub folders: Vec<Folder>,
    pub entries: Vec<Entry>,
}

impl Legacy {
    fn executable(id: &str, path: &Path) -> bool {
        path.is_absolute() && catalog::identify(path).is_some_and(|e| e.id == id)
    }

    fn folder(folder: &Folder) -> bool {
        folder.path.is_absolute() && EMULATORS.iter().any(|e| e.id == folder.emulator)
    }

    fn exclusion(path: &Path) -> bool {
        !path.as_os_str().is_empty()
            && path
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
    }

    fn game(entry: &Entry) -> bool {
        entry.target.is_absolute()
            && EMULATORS.iter().any(|e| {
                e.id == entry.emulator
                    && e.systems.iter().any(|s| catalog::accepts(s, &entry.target))
            })
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self
            .executables
            .iter()
            .all(|(id, p)| Self::executable(id, p))
            || !self
                .folders
                .iter()
                .all(|f| Self::folder(f) && f.removed.iter().all(|p| Self::exclusion(p)))
            || !self.entries.iter().all(Self::game)
        {
            return Err("Invalid emulator, game or folder in the saved profile.".into());
        }
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.executables.len() + self.folders.len() + self.entries.len()
    }

    pub(crate) fn read(profile: &Path, issues: &mut Vec<String>) -> Self {
        let mut data = Self {
            executables: read(profile.join("emulators.json"), issues),
            folders: read(profile.join("gamefolders.json"), issues),
            entries: read(profile.join("library.json"), issues),
            skipped: 0,
        };
        let total = data.count();
        data.executables
            .retain(|id, path| Self::executable(id, path));
        data.folders.retain(Self::folder);
        for folder in &mut data.folders {
            let before = folder.removed.len();
            folder.removed.retain(|p| Self::exclusion(p));
            data.skipped += before - folder.removed.len();
        }
        data.entries.retain(Self::game);
        data.skipped += total - data.count();
        data
    }
}

pub struct Install {
    pub emu: &'static Emulator,
    pub path: PathBuf,
    pub automatic: bool,
    pub cores: Vec<retroarch::Core>,
    core_formats: Vec<retroarch::CoreFormat>,
    pub core_dir: Option<PathBuf>,
}

impl Install {
    pub fn core(&self, index: Option<usize>) -> Option<&retroarch::Core> {
        index.and_then(|i| self.cores.get(i))
    }

    pub fn match_id(&self, core: Option<usize>) -> &str {
        self.core(core).map_or(self.emu.id, |c| &c.id)
    }

    pub fn label(&self, core: Option<usize>) -> String {
        match self.core(core) {
            Some(core) => format!("RetroArch / {}", core.name),
            None => self.emu.name.into(),
        }
    }
}

#[derive(Clone)]
pub enum Runner {
    /// Index into `Library::installs`.
    Emulator(usize),
    Program(Arc<Program>),
    /// Found by a store (the game's system says which). Steam, Epic and
    /// Riot games start through the store's .exe with arguments naming the
    /// game, Microsoft Store games through Explorer; GOG games start their
    /// own .exe.
    Store {
        client: Arc<Program>,
        /// A cached image, or the game's .exe.
        icon: Option<PathBuf>,
        /// The cover's cache key and, if the catalog names it, its URL.
        cover: Option<(String, Option<String>)>,
    },
}

#[derive(Clone)]
pub struct Game {
    pub launch: options::LaunchSettings,
    pub archive: Option<archive::Member>,
    pub manual: bool,
    pub runner: Runner,
    pub core: Option<usize>,
    pub discs: Arc<[PathBuf]>,
    pub start_disc: Option<usize>,
    pub path: PathBuf,
    pub name: String,
    pub search: String,
    pub system: &'static str,
    pub favorite: bool,
    pub hidden: bool,
    pub edits: Edits,
    pub disc_code: Option<String>,
    original: String,
    default_favorite: bool,
    default_hidden: bool,
    pub custom: Vec<PathBuf>,
    pub icon: String,
}

impl Game {
    pub fn install(&self) -> Option<usize> {
        match self.runner {
            Runner::Emulator(index) => Some(index),
            Runner::Program(_) | Runner::Store { .. } => None,
        }
    }

    /// An added program, not a store's game.
    pub fn program(&self) -> Option<&Program> {
        match &self.runner {
            Runner::Program(program) => Some(program),
            Runner::Emulator(_) | Runner::Store { .. } => None,
        }
    }

    /// The entry in `KINDS` that shows or hides this card.
    pub fn kind(&self) -> &'static str {
        match self.runner {
            Runner::Emulator(_) => "emulators",
            Runner::Program(_) if self.system == "pc" && ports::lookup(self).is_some() => "ports",
            // A store's system has the same ID as its kind.
            Runner::Program(_) | Runner::Store { .. } => self.system,
        }
    }

    /// What edits, covers and orders are saved under: the game's path, and for
    /// Steam its app ID too, since games such as Half-Life and Counter-Strike
    /// share a folder. A file name can't hold the "|".
    pub fn saved_as(&self) -> PathBuf {
        let mut path = self.path.clone();
        if let Runner::Store { client, .. } = &self.runner
            && self.system == "steam"
        {
            let id = client.arguments.rsplit('/').next().unwrap_or_default();
            path.as_mut_os_string().push(format!("|{id}"));
        }
        path
    }

    /// A program or store game: one file or folder, no emulator.
    fn listed(path: PathBuf, name: String, runner: Runner, system: &'static str) -> Self {
        Self {
            launch: Default::default(),
            archive: None,
            manual: false,
            runner,
            core: None,
            discs: Arc::default(),
            start_disc: None,
            path,
            search: name.to_lowercase(),
            system,
            favorite: false,
            hidden: false,
            edits: Edits::default(),
            disc_code: None,
            original: name.clone(),
            name,
            default_favorite: false,
            default_hidden: false,
            custom: vec![],
            icon: String::new(),
        }
    }

    pub fn first_disc(&self) -> &Path {
        self.discs.first().unwrap_or(&self.path)
    }

    pub fn native_playlist(&self, install: &Install) -> bool {
        catalog::playlist(&self.path)
            && (matches!(install.emu.id, "duckstation" | "dolphin")
                || install.core(self.core).is_some_and(|c| c.native_playlist))
    }

    pub fn apply(&mut self, edits: Edits) {
        self.favorite = edits.favorite.unwrap_or(self.default_favorite);
        self.hidden = edits.hidden.unwrap_or(self.default_hidden);
        self.name = edits.title.as_ref().unwrap_or(&self.original).clone();
        self.search = self.name.to_lowercase();
        self.edits = edits;
    }
}

pub const MIXED: &str = "mixed";

/// What "Show in library" turns on and off, in the order shown.
pub const KINDS: [(&str, &str); 9] = [
    ("emulators", "Emulators"),
    ("ports", "PC ports"),
    ("steam", "Steam"),
    ("epic", "Epic Games"),
    ("gog", "GOG"),
    ("riot", "Riot Games"),
    ("microsoft", "Microsoft Store"),
    ("pc", "Other PC games"),
    ("programs", "Programs"),
];

pub struct Pending {
    pub path: PathBuf,
    pub reason: String,
    pub manual: bool,
}

#[derive(Default)]
pub struct Library {
    pub add_report: Option<String>,
    pub first_run: bool,
    pub restored: bool,
    pub recovery_needed: bool,
    pub database: Option<PathBuf>,
    pub downloads: bool,
    pub view_layouts: HashMap<String, crate::store::ViewLayout>,
    pub view_sorts: HashMap<String, crate::store::ViewSort>,
    /// The keys of the games in each view the user arranged, in order.
    pub view_orders: HashMap<String, Vec<String>>,
    /// The pages the user made, in the order shown.
    pub pages: Vec<crate::store::Page>,
    /// The `KINDS` turned off, so a kind added later starts out shown.
    pub off: HashSet<&'static str>,
    pub sources: Sources,
    pub legacy: Arc<Legacy>,
    pub imported: bool,
    pub import_ready: bool,
    pub reused_headers: usize,
    pub reused_archives: usize,
    pub installs: Vec<Install>,
    pub games: Vec<Game>,
    pub(crate) playlists: HashMap<String, sets::Playlist>,
    pub pending: Vec<Pending>,
    pub missing: HashSet<String>,
    pub issues: Vec<String>,
    pub elapsed: Duration,
    pub covers: PathBuf,
}

impl Library {
    pub fn shows(&self, game: &Game) -> bool {
        self.off.is_empty() || !self.off.contains(game.kind())
    }

    /// Puts a view's games, given A to Z, in the order chosen for it.
    pub fn arrange(&self, view: &str, games: &mut [usize]) {
        use crate::store::ViewSort::*;
        match self.view_sorts.get(view).copied().unwrap_or_default() {
            Name => {}
            Source => games.sort_by_cached_key(|&i| catalog::system_name(self.games[i].system)),
            Own => {
                let saved = self.view_orders.get(view).into_iter().flatten();
                let places: HashMap<_, _> = saved.zip(0..).collect();
                // Games added since then go last, A to Z.
                games.sort_by_cached_key(|&i| {
                    let place = places.get(&key(&self.games[i].saved_as()));
                    place.copied().unwrap_or(usize::MAX)
                });
            }
        }
    }

    /// The page the game was moved to, as an index into `pages`.
    pub fn page(&self, game: &Game) -> Option<usize> {
        let name = game.edits.page.as_ref()?;
        self.pages.iter().position(|page| page.name == *name)
    }
}

/// A view's new order. Games it isn't showing now, such as hidden ones or those
/// on an unplugged drive, stay behind the game they followed.
pub fn rearranged(old: &[String], shown: Vec<String>) -> Vec<String> {
    let visible: HashSet<_> = shown.iter().collect();
    let mut after = HashMap::<Option<&String>, Vec<&String>>::new();
    let mut leader = None;
    for id in old {
        if visible.contains(id) {
            leader = Some(id);
        } else {
            after.entry(leader).or_default().push(id);
        }
    }
    let mut order: Vec<String> = after.remove(&None).into_iter().flatten().cloned().collect();
    for id in &shown {
        order.push(id.clone());
        order.extend(after.remove(&Some(id)).into_iter().flatten().cloned());
    }
    order
}

pub fn key(path: &Path) -> String {
    use std::os::windows::ffi::OsStrExt;
    let mut text = String::new();
    for c in char::decode_utf16(path.as_os_str().encode_wide()) {
        match c {
            Ok(c) => text.push(c),
            // Windows allows half of a surrogate pair in a name but never `<`,
            // so two broken names can't share a key.
            Err(e) => text.push_str(&format!("<{:x}>", e.unpaired_surrogate())),
        }
    }
    text.replace('/', "\\").to_lowercase()
}

fn read<T: serde::de::DeserializeOwned + Default>(file: PathBuf, issues: &mut Vec<String>) -> T {
    match fs::File::open(&file) {
        Ok(f) => match serde_json::from_reader(io::BufReader::new(f)) {
            Ok(data) => return data,
            Err(e) => issues.push(note(&file, "file", io::ErrorKind::InvalidData, e)),
        },
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            issues.push(note(&file, "file", e.kind(), e))
        }
        _ => {}
    }
    T::default()
}

/// A scan note about a folder or file Windows would not give: what happened
/// in plain words on the first line; the full path and Windows' own message
/// on the second, for troubleshooting.
pub(crate) fn note(
    path: &Path,
    noun: &str,
    kind: io::ErrorKind,
    error: impl std::fmt::Display,
) -> String {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let what = match kind {
        io::ErrorKind::PermissionDenied => format!("Addedami couldn't access the {noun} {name}."),
        io::ErrorKind::NotFound => format!("The {noun} {name} could no longer be found."),
        _ => format!("Addedami couldn't read the {noun} {name}."),
    };
    format!("{what}\n{} — {error}", path.display())
}

// Stop at junctions and symlinks. A large or inaccessible game folder must not
// prevent a later folder from being scanned.
pub(crate) fn walk(root: &Path, depth: u8, mut visit: impl FnMut(fs::DirEntry)) -> io::Result<()> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let mut todo = vec![(root.to_owned(), depth)];
    let mut budget = 20_000;
    let mut problem = Ok(());
    while let Some((dir, left)) = todo.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                problem = Err(io::Error::new(e.kind(), note(&dir, "folder", e.kind(), e)));
                continue;
            }
        };
        for entry in entries {
            if budget == 0 {
                return Err(io::Error::other(format!(
                    "Stopped at 20,000 entries in {}",
                    root.display()
                )));
            }
            budget -= 1;
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_file() {
                visit(entry);
            } else if left > 0
                && kind.is_dir()
                && entry.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
            {
                todo.push((entry.path(), left - 1));
            }
        }
    }
    problem
}

fn discover(lib: &mut Library, installed: Vec<PathBuf>, roots: Vec<PathBuf>) {
    let mut saved = lib.legacy.executables.clone();
    saved.extend(lib.sources.executables.clone());
    let mut found = HashMap::new();
    let mut remember = |file: PathBuf| {
        if file.is_absolute()
            && let Some(emu) = catalog::identify(&file)
            && file.is_file()
        {
            found.entry(emu.id).or_insert(file);
        }
    };
    for file in installed {
        remember(file);
    }
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        // A portable RetroArch distribution includes thousands of unrelated assets.
        if root.file_name().is_some_and(|n| {
            n.eq_ignore_ascii_case("RetroArch") || n.eq_ignore_ascii_case("RetroArch-Win64")
        }) && root.join("retroarch.exe").is_file()
        {
            remember(root.join("retroarch.exe"));
            continue;
        }
        let programs = ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(std::env::var_os)
            .any(|dir| root == dir);
        let mut candidates = vec![];
        let result = walk(&root, if programs { 1 } else { 3 }, |file| {
            if catalog::identify(Path::new(&file.file_name())).is_some() {
                candidates.push(file.path());
            }
        });
        if let Err(err) = result {
            lib.issues.push(err.to_string());
        }
        candidates.sort();
        for path in candidates {
            remember(path);
        }
    }
    for emu in EMULATORS {
        let selected = saved.remove(emu.id).filter(|p| {
            p.is_absolute() && catalog::identify(p).is_some_and(|e| e.id == emu.id) && p.is_file()
        });
        let automatic = selected.is_none();
        if let Some(path) = selected.or_else(|| found.remove(emu.id)) {
            let dirs = (emu.id == "retroarch").then(|| retroarch::Directories::read(&path));
            let (cores, core_formats) = dirs.as_ref().map(|d| d.discover()).unwrap_or_default();
            lib.installs.push(Install {
                cores,
                core_formats,
                core_dir: dirs.map(|d| d.cores),
                emu,
                path,
                automatic,
            });
        }
    }
}

fn custom(entry: &Entry, covers: &Path) -> Vec<PathBuf> {
    if entry.id.is_empty()
        || entry.id.len() > 64
        || !entry
            .id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        || entry.cover.is_empty()
        || entry.cover.len() > 20
        || !entry.cover.bytes().all(|c| c.is_ascii_digit())
    {
        return vec![];
    }
    let dir = covers.join("custom");
    vec![
        dir.join(format!("{}.{}.png", entry.id, entry.cover)),
        dir.join(format!("{}.png", entry.id)),
    ]
}

pub fn scan(store: Option<&mut Store>) -> Library {
    let start = Instant::now();
    let Some(base) = dirs::data_dir() else {
        return Library {
            issues: vec!["Windows AppData is unavailable".into()],
            ..Default::default()
        };
    };
    let mut lib = config::without_media_dialogs(|| {
        collect_with_stores(
            &base.join("Addedami"),
            store,
            config::installed(),
            config::search_roots(),
            Stores {
                steam: config::steam_roots().collect(),
                epic: config::epic(),
                gog: gog::installed(),
                gog_art: gog::accounts(),
                riot: std::env::var_os("ProgramData")
                    .and_then(|data| riot::installed(&PathBuf::from(data).join("Riot Games"))),
                microsoft: microsoft::installed(),
            },
        )
    });
    lib.elapsed = start.elapsed();
    lib
}

pub(crate) fn collect(
    profile: &Path,
    store: Option<&mut Store>,
    installed: Vec<PathBuf>,
    roots: Vec<PathBuf>,
) -> Library {
    collect_with_stores(profile, store, installed, roots, Stores::default())
}

/// Where to look for store games. Tests pass none, so they never see the
/// PC's own.
#[derive(Default)]
pub(crate) struct Stores {
    /// Steam client folders, most likely first.
    pub steam: Vec<PathBuf>,
    /// The Epic Games Launcher's .exe and its data folder.
    pub epic: Option<(PathBuf, PathBuf)>,
    pub gog: Vec<gog::Game>,
    /// GOG Galaxy's image cache, one folder per account.
    pub gog_art: Vec<PathBuf>,
    /// RiotClientServices.exe and the games it installed.
    pub riot: Option<(PathBuf, Vec<riot::Game>)>,
    /// Explorer and the games Windows lists as installed.
    pub microsoft: Option<(PathBuf, Vec<microsoft::Game>)>,
}

pub(crate) fn collect_with_stores(
    profile: &Path,
    store: Option<&mut Store>,
    installed: Vec<PathBuf>,
    roots: Vec<PathBuf>,
    stores: Stores,
) -> Library {
    let mut lib = Library {
        covers: profile.join("covers"),
        ..Default::default()
    };
    let mut cache = ScanCache::default();
    // A damaged cache must not discard the user's choices or snapshot.
    let snapshot = store.as_ref().and_then(|db| {
        let mut report = |err| {
            lib.issues
                .push(format!("Could not load native library data. {err}"))
        };
        if let Ok((file, enabled)) = db.artwork().map_err(&mut report) {
            lib.database = Some(file);
            lib.downloads = enabled;
        }
        lib.sources = db.sources().map_err(&mut report).unwrap_or_default();
        cache.launch = db
            .launch_settings(&mut lib.sources.warnings)
            .map_err(&mut report)
            .unwrap_or_default();
        cache.edits = db.edits().map_err(&mut report).unwrap_or_default();
        cache.matches = db.matches().map_err(&mut report).unwrap_or_default();
        // Keep a missing saved core reviewable even if it was the only
        // provider for this format. Archive members have virtual paths.
        for (id, choice) in &cache.matches {
            if choice.emulator.starts_with("retroarch:") {
                cache.core_matches.insert(id.clone());
                for parent in Path::new(id)
                    .ancestors()
                    .skip(1)
                    .filter(|p| catalog::archive(p))
                {
                    cache.core_matches.insert(key(parent));
                }
            }
        }
        cache.discs = db.discs().map_err(&mut report).unwrap_or_default();
        lib.view_layouts = db.view_layouts().map_err(&mut report).unwrap_or_default();
        lib.view_sorts = db.view_sorts().map_err(&mut report).unwrap_or_default();
        lib.view_orders = db.view_orders().map_err(&mut report).unwrap_or_default();
        lib.pages = db.pages().map_err(&mut report).unwrap_or_default();
        lib.off = db.kinds_off().map_err(&mut report).unwrap_or_default();
        db.snapshot().map_err(report).unwrap_or_default()
    });
    lib.recovery_needed = !lib.issues.is_empty();
    cache.archives = archive::Cache::new(lib.database.as_deref());
    if let Some(root) = lib.database.as_deref().and_then(Path::parent) {
        archive::cleanup(&root.join("roms"));
    }
    lib.imported = snapshot.is_some();
    let legacy = Arc::new(snapshot.unwrap_or_else(|| Legacy::read(profile, &mut lib.issues)));
    lib.import_ready = lib.imported || (lib.issues.is_empty() && store.is_some());
    lib.issues.append(&mut lib.sources.warnings);
    lib.legacy = legacy.clone();
    discover(&mut lib, installed, roots);
    let folders: Vec<_> = legacy
        .folders
        .iter()
        .chain(&lib.sources.folders)
        .cloned()
        .collect();
    let mut seen = HashSet::new();
    for folder in &folders {
        for removed in &folder.removed {
            seen.insert(key(&folder.path.join(removed)));
        }
    }
    // Explicitly adding a file overrides an old folder exclusion, but a
    // selected disc sheet still suppresses its tracks in every source.
    for path in &lib.sources.files {
        seen.remove(&key(path));
        if catalog::archive(path) {
            cache.explicit.insert(key(path));
        }
    }
    for file in &lib.sources.files {
        if let Some(tracks) = tracks(file) {
            seen.extend(tracks.iter().map(|track| key(track)));
        }
    }
    let mut profiles = HashMap::new();
    for entry in &legacy.entries {
        if entry.target.is_absolute()
            && let Some(index) = lib.installs.iter().position(|i| i.emu.id == entry.emulator)
            && let Ok(meta) = entry.target.metadata()
            && meta.is_file()
        {
            let scope = profiles.entry(index).or_insert_with(|| {
                let mut scope = Scope::default();
                scope.include(index, &lib.installs[index]);
                scope
            });
            lib.add(scope, entry.clone(), meta, &mut seen, &mut cache);
        }
    }

    // Scan shared roots once. Keep top-level and recursive associations
    // separate so a non-recursive source never claims games in subfolders.
    let mut roots = HashMap::new();
    for (index, install) in lib.installs.iter().enumerate() {
        let emu = install.emu;
        let configured = config::folders(emu.id, install.path.parent().unwrap());
        let saved = folders
            .iter()
            .filter(|f| (f.emulator == emu.id || f.emulator == MIXED) && f.path.is_absolute())
            .map(|f| (f.path.clone(), f.recursive, f.emulator == MIXED));
        for (path, recursive, mixed) in configured
            .into_iter()
            .map(|(p, r)| (p, r, false))
            .chain(saved)
        {
            let root = roots.entry(key(&path)).or_insert_with(|| Root {
                path,
                top: Scope::default(),
                nested: Scope::default(),
            });
            root.top.include(index, install);
            root.top.mixed |= mixed;
            if recursive {
                root.nested.include(index, install);
                root.nested.mixed |= mixed;
            }
        }
    }
    let mut roots: Vec<_> = roots.into_values().collect();
    roots.sort_by(|a, b| b.path.cmp(&a.path));
    for root in roots {
        let mut files = vec![];
        let depth = if root.nested.formats.is_empty() && !root.nested.retroarch {
            0
        } else {
            3
        };
        let result = walk(&root.path, depth, |file| {
            let path = file.path();
            let scope = if path.parent() == Some(&root.path) {
                &root.top
            } else {
                &root.nested
            };
            if (scope.candidates(&path).is_some()
                || (scope.archives && catalog::archive(&path))
                || scope.saved_core(&path, &cache))
                && let Ok(meta) = file.metadata()
            {
                files.push((path, meta, scope));
            }
        });
        if let Err(e) = result {
            lib.issues.push(e.to_string());
        }
        for (file, _, _) in &files {
            if let Some(tracks) = tracks(file) {
                seen.extend(tracks.iter().map(|track| key(track)));
            }
        }
        for (target, meta, scope) in files {
            lib.add(
                scope,
                Entry {
                    target,
                    ..Default::default()
                },
                meta,
                &mut seen,
                &mut cache,
            );
        }
    }
    // Existing folder associations and imported titles take precedence.
    let mut singles = Scope {
        mixed: true,
        ..Default::default()
    };
    for (index, install) in lib.installs.iter().enumerate() {
        singles.include(index, install);
    }
    for index in 0..lib.sources.files.len() {
        let target = &lib.sources.files[index];
        if seen.contains(&key(target)) {
            continue;
        }
        match target.metadata() {
            Ok(meta) if meta.is_file() => lib.add(
                &singles,
                Entry {
                    target: target.clone(),
                    ..Default::default()
                },
                meta,
                &mut seen,
                &mut cache,
            ),
            _ => {
                lib.missing.insert(key(target));
                lib.issues.push(format!(
                    "Game file unavailable. {} Locate it in Settings > Library.",
                    target.display()
                ));
            }
        }
    }
    lib.reused_archives = cache.archives.hits;
    cache.archives.save();
    lib.group_discs();
    for saved in &lib.sources.programs {
        if !saved.program.target.is_file() {
            lib.missing.insert(key(&saved.path));
            lib.issues.push(format!(
                "Program unavailable. {} Locate it in Settings > Library.",
                saved.program.target.display()
            ));
            continue;
        }
        let mut game = Game::listed(
            saved.path.clone(),
            catalog::title(&saved.path, ""),
            Runner::Program(saved.program.clone()),
            if saved.game { "pc" } else { "programs" },
        );
        if let Some(edits) = cache.edits.remove(&key(&saved.path)) {
            game.apply(edits);
        }
        lib.games.push(game);
    }
    add_steam(&mut lib, stores.steam, &mut cache.edits);
    if let Some((launcher, data)) = stores.epic {
        add_epic(&mut lib, launcher, &data, &mut cache.edits);
    }
    add_gog(&mut lib, stores.gog, &stores.gog_art, &mut cache.edits);
    if let Some((client, games)) = stores.riot {
        add_riot(&mut lib, client, games, &mut cache.edits);
    }
    if let Some((explorer, games)) = stores.microsoft {
        add_microsoft(&mut lib, explorer, games, &mut cache.edits);
    }
    if !lib.pending.is_empty() {
        lib.pending.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        lib.issues.push(format!(
            "{} files need a console or emulator. Open Review matches to choose.",
            lib.pending.len()
        ));
    }
    if let Some(db) = store
        && let Err(err) = db.save_discs(cache.changed)
    {
        lib.issues.push(format!("Could not save disc cache. {err}"));
    }
    lib.games
        .sort_unstable_by(|a, b| a.search.cmp(&b.search).then_with(|| a.path.cmp(&b.path)));
    lib
}

fn add_steam(lib: &mut Library, roots: Vec<PathBuf>, edits: &mut HashMap<String, Edits>) {
    let Some(client) = roots
        .iter()
        .find(|root| config::drive_path(root) && root.join("steam.exe").is_file())
        .cloned()
    else {
        return;
    };
    let grids = steam::grids(&client);
    // Only the client that starts the games: a folder left by a moved Steam
    // can still hold old manifests.
    for app in steam::installed(&config::steam_libraries([client.clone()])) {
        let art = steam::art(&client, &grids, app.id);
        let runner = Runner::Store {
            client: Arc::new(Program {
                target: client.join("steam.exe"),
                // The command Windows runs for a steam:// link. The ID is a
                // number, so nothing from the manifest reaches the line.
                arguments: format!("-- steam://rungameid/{}", app.id),
                start_in: Some(client.clone()),
            }),
            icon: art.icon,
            cover: None,
        };
        let mut game = Game::listed(app.folder, app.name, runner, "steam");
        game.custom = art.covers;
        if let Some(saved) = edits.remove(&key(&game.saved_as())) {
            game.apply(saved);
        }
        lib.games.push(game);
    }
}

fn add_epic(lib: &mut Library, launcher: PathBuf, data: &Path, edits: &mut HashMap<String, Edits>) {
    let apps = epic::installed(data);
    let mut covers = if apps.is_empty() {
        HashMap::new()
    } else {
        epic::covers(data)
    };
    let client = |arguments| {
        Arc::new(Program {
            target: launcher.clone(),
            arguments,
            start_in: launcher.parent().map(Path::to_owned),
        })
    };
    for app in apps {
        let runner = Runner::Store {
            client: client(app.launch()),
            icon: app.exe.clone().filter(|exe| exe.is_file()),
            // The URL's checksum in the key: new store art, such as a new
            // season's, is a new URL and so a new download.
            cover: covers.remove(&app.item).map(|url| {
                let crc = crc32fast::hash(url.as_bytes());
                (format!("epic-{}-{crc:08x}", app.item.1), Some(url))
            }),
        };
        let mut game = Game::listed(app.folder, app.name, runner, "epic");
        if let Some(saved) = edits.remove(&key(&game.path)) {
            game.apply(saved);
        }
        lib.games.push(game);
    }
}

fn add_riot(
    lib: &mut Library,
    client: PathBuf,
    games: Vec<riot::Game>,
    edits: &mut HashMap<String, Edits>,
) {
    for found in games {
        let runner = Runner::Store {
            client: Arc::new(Program {
                target: client.clone(),
                arguments: found.arguments(),
                start_in: client.parent().map(Path::to_owned),
            }),
            icon: found.icon.clone(),
            cover: Some((found.key(), None)),
        };
        let mut game = Game::listed(found.folder, found.name, runner, "riot");
        if let Some(saved) = edits.remove(&key(&game.path)) {
            game.apply(saved);
        }
        lib.games.push(game);
    }
}

fn add_microsoft(
    lib: &mut Library,
    explorer: PathBuf,
    games: Vec<microsoft::Game>,
    edits: &mut HashMap<String, Edits>,
) {
    for found in games {
        let link = found.link();
        let runner = Runner::Store {
            client: Arc::new(Program {
                target: explorer.clone(),
                arguments: link.clone(),
                start_in: None,
            }),
            icon: found.icon,
            cover: found.store_id.map(|id| (format!("microsoft-{id}"), None)),
        };
        let mut game = Game::listed(link.into(), found.name, runner, "microsoft");
        if let Some(saved) = edits.remove(&key(&game.path)) {
            game.apply(saved);
        }
        lib.games.push(game);
    }
}

fn add_gog(
    lib: &mut Library,
    games: Vec<gog::Game>,
    art: &[PathBuf],
    edits: &mut HashMap<String, Edits>,
) {
    for found in games {
        let (covers, icon) = gog::art(art, found.id);
        let runner = Runner::Store {
            icon: icon.or_else(|| Some(found.program.target.clone())),
            client: Arc::new(found.program),
            cover: None,
        };
        let mut game = Game::listed(found.folder, found.name, runner, "gog");
        game.custom = covers;
        if let Some(saved) = edits.remove(&key(&game.path)) {
            game.apply(saved);
        }
        lib.games.push(game);
    }
}

#[derive(Default)]
struct ScanCache {
    launch: HashMap<String, HashMap<String, options::LaunchSettings>>,
    core_matches: HashSet<String>,
    archives: archive::Cache,
    explicit: HashSet<String>,
    matches: HashMap<String, GameMatch>,
    edits: HashMap<String, Edits>,
    discs: HashMap<String, Disc>,
    changed: Vec<(String, Disc)>,
}

mod archive;
pub mod launch;
mod matching;
pub mod options;
mod sets;
use matching::{Root, Scope, Selection};

impl Library {
    fn add(
        &mut self,
        scope: &Scope,
        entry: Entry,
        meta: fs::Metadata,
        seen: &mut HashSet<String>,
        cache: &mut ScanCache,
    ) {
        let path = &entry.target;
        let path_key = key(path);
        if !path.is_absolute() || seen.contains(&path_key) {
            return;
        }
        if catalog::archive(path) {
            let explicit = cache.explicit.contains(&path_key);
            let members = match cache.archives.list(path, &path_key, &meta) {
                Ok(members) => members,
                Err(reason) => {
                    seen.insert(path_key);
                    if explicit {
                        self.issues
                            .push(format!("Skipped archive {}. {reason}", path.display()));
                    }
                    return;
                }
            };
            if members.is_empty() {
                if explicit {
                    self.issues.push(format!(
                        "No supported cartridge ROMs in {}.",
                        path.display()
                    ));
                }
                seen.insert(path_key);
                return;
            }
            if scope.mixed {
                seen.insert(path_key);
            }
            // Overlapping folders may have different emulator scopes. Deduplicate
            // the virtual member paths so a second scope can still add other ROMs.
            for member in members {
                let target = member.identity();
                if scope.mixed
                    || scope.candidates(&target).is_some()
                    || scope.saved_core(&target, cache)
                {
                    self.add(
                        scope,
                        Entry {
                            target,
                            archive: Some(member),
                            ..Default::default()
                        },
                        meta.clone(),
                        seen,
                        cache,
                    );
                }
            }
            return;
        }
        if is_bios(path, meta.len()) {
            return;
        }
        if catalog::playlist(path) {
            match sets::Playlist::read(path) {
                Ok(Some(list)) => {
                    self.playlists.insert(path_key.clone(), list);
                }
                Ok(None) => {
                    seen.insert(path_key);
                    return;
                }
                Err(reason) => {
                    seen.insert(path_key);
                    self.issues
                        .push(format!("Skipped playlist {}. {reason}", path.display()));
                    return;
                }
            }
        }
        let manual = cache.matches.contains_key(&path_key);
        let Selection {
            target:
                matching::Candidate {
                    install,
                    system,
                    core,
                },
            code: disc_code,
        } = match self.select(scope, &entry, &path_key, &meta, cache) {
            Ok(selection) => selection,
            Err(reason) => {
                seen.insert(path_key);
                self.pending.push(Pending {
                    path: entry.target,
                    reason,
                    manual,
                });
                return;
            }
        };
        let name = catalog::title(path, entry.name.trim());
        let edits = cache.edits.remove(&path_key);
        let launch = cache
            .launch
            .remove(&path_key)
            .and_then(|mut choices| choices.remove(self.installs[install].match_id(core)))
            .unwrap_or_default();
        let list = self.playlists.get(&path_key);
        seen.insert(path_key);
        let mut game = Game {
            launch,
            core,
            manual,
            runner: Runner::Emulator(install),
            system,
            original: name.clone(),
            default_favorite: entry.favorite,
            default_hidden: entry.hidden,
            hidden: entry.hidden,
            edits: Edits::default(),
            discs: list.map(|list| list.discs.clone()).unwrap_or_default(),
            start_disc: None,
            disc_code: disc_code.or_else(|| list.and_then(|list| list.code.clone())),
            search: name.to_lowercase(),
            name,
            favorite: entry.favorite,
            custom: custom(&entry, &self.covers),
            archive: entry.archive,
            path: entry.target,
            icon: if entry.emulator == self.installs[install].emu.id
                && (entry.system.is_empty() || entry.system == system)
            {
                entry.icon
            } else {
                String::new()
            },
        };
        if let Some(edits) = edits {
            game.apply(edits);
        }
        self.games.push(game);
    }

    #[cfg(test)]
    pub fn command(&self, index: usize) -> Result<std::process::Command, String> {
        self.plan(index)?.command()
    }
}

pub fn tracks(path: &Path) -> Option<Vec<PathBuf>> {
    let ext = path.extension()?;
    let cue = ext.eq_ignore_ascii_case("cue");
    if !cue && !ext.eq_ignore_ascii_case("gdi") {
        return None;
    }
    // None means this is a standalone game. A bad sheet must still be
    // recognized as a sheet so the launcher refuses an incomplete dump.
    Some(read_tracks(path, cue).unwrap_or_default())
}

fn read_tracks(path: &Path, cue: bool) -> Option<Vec<PathBuf>> {
    if path.metadata().ok()?.len() > 65536 {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let expected = if cue {
        None
    } else {
        Some(lines.next()?.parse::<usize>().ok()?)
    };
    let mut files = Vec::new();
    for line in lines {
        let mut fields = line.split_whitespace();
        let first = fields.next()?;
        if cue {
            if !first.eq_ignore_ascii_case("file") {
                continue;
            }
        } else {
            // GDI records begin with track number, sector, type and sector size.
            if first.parse::<usize>().ok()? != files.len() + 1 {
                return None;
            }
            for _ in 0..3 {
                fields.next()?.parse::<u32>().ok()?;
            }
        }
        let token = fields.next()?;
        let name = if token.starts_with('"') {
            let (name, tail) = line.split_once('"')?.1.split_once('"')?;
            if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
                return None;
            }
            name
        } else {
            token
        };
        if name.is_empty() || name.contains(['/', '\\', ':', '"']) || matches!(name, "." | "..") {
            return None;
        }
        files.push(path.with_file_name(name));
    }
    if expected.is_some_and(|n| n != files.len()) {
        return None;
    }
    Some(files)
}

#[cfg(test)]
mod tests;
