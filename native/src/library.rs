use crate::{
    catalog::{self, EMULATORS, Emulator},
    config,
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub struct Sources {
    pub executables: HashMap<String, PathBuf>,
    pub folders: Vec<Folder>,
}

#[derive(Clone, Deserialize)]
pub struct Folder {
    pub emulator: String,
    pub path: PathBuf,
    pub recursive: bool,
    #[serde(default)]
    pub removed: Vec<PathBuf>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    emulator: String,
    target: PathBuf,
    name: String,
    system: String,
    id: String,
    cover: String,
    icon: String,
    hidden: bool,
    favorite: bool,
}

pub struct Install {
    pub emu: &'static Emulator,
    pub path: PathBuf,
    pub automatic: bool,
}

pub struct Game {
    pub install: usize,
    pub path: PathBuf,
    pub name: String,
    pub search: String,
    pub system: &'static str,
    pub favorite: bool,
    pub custom: Vec<PathBuf>,
    pub icon: String,
}

#[derive(Default)]
pub struct Library {
    pub installs: Vec<Install>,
    pub games: Vec<Game>,
    pub issues: Vec<String>,
    pub elapsed: Duration,
    pub covers: PathBuf,
}

fn key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

fn read<T: serde::de::DeserializeOwned + Default>(file: PathBuf, issues: &mut Vec<String>) -> T {
    match fs::File::open(&file) {
        Ok(f) => match serde_json::from_reader(io::BufReader::new(f)) {
            Ok(data) => return data,
            Err(e) => issues.push(format!("{} — {e}", file.display())),
        },
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            issues.push(format!("{} — {e}", file.display()))
        }
        _ => {}
    }
    T::default()
}

// Stop at junctions and symlinks. A large or inaccessible game folder must not
// prevent a later folder from being scanned.
fn walk(root: &Path, depth: u8, mut visit: impl FnMut(fs::DirEntry)) -> io::Result<()> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let mut todo = vec![(root.to_owned(), depth)];
    let mut budget = 20_000;
    let mut problem = Ok(());
    while let Some((dir, left)) = todo.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                problem = Err(io::Error::new(e.kind(), format!("{} — {e}", dir.display())));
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

fn discover(
    profile: &Path,
    sources: &Sources,
    lib: &mut Library,
    installed: Vec<PathBuf>,
    roots: Vec<PathBuf>,
) {
    let mut saved: HashMap<String, PathBuf> = read(profile.join("emulators.json"), &mut lib.issues);
    saved.extend(sources.executables.clone());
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
            lib.installs.push(Install {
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

pub fn scan(sources: Sources) -> Library {
    let start = Instant::now();
    let Some(base) = dirs::data_dir() else {
        return Library {
            issues: vec!["Windows AppData is unavailable".into()],
            ..Default::default()
        };
    };
    let mut lib = collect(
        &base.join("Addedami"),
        sources,
        config::installed(),
        config::search_roots(),
    );
    lib.elapsed = start.elapsed();
    lib
}

fn collect(
    profile: &Path,
    sources: Sources,
    installed: Vec<PathBuf>,
    roots: Vec<PathBuf>,
) -> Library {
    let mut lib = Library {
        covers: profile.join("covers"),
        ..Default::default()
    };
    discover(profile, &sources, &mut lib, installed, roots);
    let entries: Vec<Entry> = read(profile.join("library.json"), &mut lib.issues);
    let mut folders: Vec<Folder> = read(profile.join("gamefolders.json"), &mut lib.issues);
    folders.extend(sources.folders);
    let mut seen = HashSet::new();
    for folder in &folders {
        for removed in &folder.removed {
            seen.insert(key(&folder.path.join(removed)));
        }
    }
    for entry in entries {
        if entry.hidden {
            seen.insert(key(&entry.target));
            continue;
        }
        if entry.target.is_absolute()
            && let Some(index) = lib.installs.iter().position(|i| i.emu.id == entry.emulator)
            && let Ok(meta) = entry.target.metadata()
            && meta.is_file()
        {
            lib.add(index, entry, meta.len(), &mut seen);
        }
    }
    for index in 0..lib.installs.len() {
        let install = &lib.installs[index];
        let emu = install.emu;
        let mut paths = config::folders(emu.id, install.path.parent().unwrap());
        paths.extend(
            folders
                .iter()
                .filter(|f| f.emulator == emu.id && f.path.is_absolute())
                .map(|f| (f.path.clone(), f.recursive)),
        );
        paths.sort_by_key(|(_, recursive)| !*recursive);
        let mut scanned = HashSet::new();
        for (path, recursive) in paths {
            if !scanned.insert(key(&path)) {
                continue;
            }
            let mut files = vec![];
            let result = walk(&path, if recursive { 3 } else { 0 }, |file| {
                let name = file.file_name();
                if emu
                    .systems
                    .iter()
                    .any(|id| catalog::accepts(id, Path::new(&name)))
                    && let Ok(meta) = file.metadata()
                {
                    // Windows supplies the file size with the directory entry.
                    files.push((file.path(), meta.len()));
                }
            });
            if let Err(e) = result {
                lib.issues.push(e.to_string());
            }
            for (file, _) in &files {
                if let Some(tracks) = tracks(file) {
                    seen.extend(tracks.iter().map(|track| key(track)));
                }
            }
            for (target, size) in files {
                lib.add(
                    index,
                    Entry {
                        target,
                        ..Default::default()
                    },
                    size,
                    &mut seen,
                );
            }
        }
    }
    lib.games
        .sort_unstable_by(|a, b| a.search.cmp(&b.search).then_with(|| a.path.cmp(&b.path)));
    lib
}

impl Library {
    fn add(&mut self, install: usize, entry: Entry, size: u64, seen: &mut HashSet<String>) {
        let path = &entry.target;
        let emu = self.installs[install].emu;
        let path_key = key(path);
        if !path.is_absolute() || seen.contains(&path_key) {
            return;
        }
        let mut systems = emu
            .systems
            .iter()
            .copied()
            .filter(|id| catalog::accepts(id, path));
        let Some(first) = systems.next() else { return };
        if first == "ps1"
            && path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("bin"))
            && matches!(size, 524288 | 4194304)
        {
            return;
        }
        let system = if systems.next().is_none() {
            first
        } else if let Some(&id) = emu.systems.iter().find(|&&id| id == entry.system) {
            id
        } else {
            crate::art::dolphin_header(path).0.unwrap_or("dolphin")
        };
        if system == "dolphin"
            && path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("iso"))
        {
            self.issues
                .push(format!("Could not identify disc {}", path.display()));
            return;
        }
        let name = catalog::title(path, entry.name.trim());
        seen.insert(path_key);
        self.games.push(Game {
            install,
            system,
            search: name.to_lowercase(),
            name,
            favorite: entry.favorite,
            custom: custom(&entry, &self.covers),
            path: entry.target,
            icon: entry.icon,
        });
    }

    pub fn command(&self, index: usize) -> Result<Command, String> {
        let game = self
            .games
            .get(index)
            .ok_or("Game is no longer in the library")?;
        let install = &self.installs[game.install];
        if !install.path.is_file() || !game.path.is_file() {
            return Err("Game or emulator has moved. Scan again to refresh your library.".into());
        }
        if let Some(files) = tracks(&game.path)
            && (files.is_empty() || files.iter().any(|p| !p.is_file()))
        {
            return Err(
                "Disc track missing or unreadable. Check the files beside the disc sheet.".into(),
            );
        }
        let mut command = Command::new(&install.path);
        command
            .current_dir(install.path.parent().unwrap())
            .args(install.emu.args)
            .arg(&game.path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(command)
    }
}

pub fn tracks(path: &Path) -> Option<Vec<PathBuf>> {
    let ext = path.extension()?;
    let cue = ext.eq_ignore_ascii_case("cue");
    if !cue && !ext.eq_ignore_ascii_case("gdi") {
        return None;
    }
    let mut files = vec![];
    if path.metadata().is_ok_and(|m| m.len() <= 65536)
        && let Ok(text) = fs::read_to_string(path)
    {
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            let mut fields = line.split_whitespace();
            let Some(first) = fields.next() else { continue };
            if cue && !first.eq_ignore_ascii_case("file") {
                continue;
            }
            if !cue && first.parse::<u32>().is_err() {
                continue;
            }
            let Some(token) = fields.nth(if cue { 0 } else { 3 }) else {
                continue;
            };
            let name = if token.starts_with('"') {
                line.split('"').nth(1).unwrap_or_default()
            } else {
                token
            };
            if name.is_empty() || name.contains(['/', '\\', ':']) || matches!(name, "." | "..") {
                return Some(vec![]);
            }
            files.push(path.with_file_name(name));
        }
    }
    Some(files)
}

#[cfg(test)]
mod tests;
