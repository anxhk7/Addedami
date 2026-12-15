use std::{
    env, fs,
    io::{BufRead, BufReader, Read},
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::{
    Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW},
    System::{
        Diagnostics::Debug::{GetThreadErrorMode, SEM_FAILCRITICALERRORS, SetThreadErrorMode},
        WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
    },
};
use winreg::{
    RegKey,
    enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
};

pub fn installed() -> Vec<PathBuf> {
    let mut paths = vec![];
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for base in [r"Software\Microsoft", r"Software\WOW6432Node\Microsoft"] {
            let Ok(key) = RegKey::predef(hive)
                .open_subkey(format!(r"{base}\Windows\CurrentVersion\Uninstall"))
            else {
                continue;
            };
            for name in key.enum_keys().flatten() {
                let Ok(app) = key.open_subkey(name) else {
                    continue;
                };
                if let Ok(icon) = app.get_value::<String, _>("DisplayIcon") {
                    let file = icon
                        .rsplit_once(',')
                        .filter(|(_, suffix)| suffix.trim().parse::<i32>().is_ok())
                        .map_or(icon.as_str(), |(file, _)| file);
                    paths.push(PathBuf::from(file.trim().trim_matches('"')));
                }
                if app
                    .get_value::<String, _>("DisplayName")
                    .is_ok_and(|name| name.eq_ignore_ascii_case("RetroArch"))
                    && let Ok(dir) = app.get_value::<String, _>("InstallLocation")
                {
                    paths.push(PathBuf::from(dir.trim_matches('"')).join("retroarch.exe"));
                }
            }
        }
    }
    paths.sort();
    for base in [dirs::data_dir(), dirs::data_local_dir()]
        .into_iter()
        .flatten()
    {
        paths.push(base.join("RetroArch/retroarch.exe"));
    }
    paths.extend(steam_retroarch(steam_roots()));
    paths
}

pub(crate) fn steam_roots() -> impl Iterator<Item = PathBuf> {
    let registered = [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (HKEY_LOCAL_MACHINE, r"Software\Valve\Steam", "InstallPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
    ]
    .into_iter()
    .filter_map(|(hive, key, value)| {
        let key = RegKey::predef(hive).open_subkey(key).ok()?;
        let path: String = key.get_value(value).ok()?;
        Some(PathBuf::from(path.trim_matches('"').replace('/', r"\")))
    });
    let common = ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|base| PathBuf::from(base).join("Steam"));
    registered.chain(common)
}

/// The Epic Games Launcher's .exe and its data folder, if it is installed:
/// the program Windows runs for its links, else its default folder.
pub(crate) fn epic() -> Option<(PathBuf, PathBuf)> {
    let data = PathBuf::from(env::var_os("ProgramData")?).join(r"Epic\EpicGamesLauncher\Data");
    let registered = RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(r"com.epicgames.launcher\shell\open\command")
        .and_then(|key| key.get_value::<String, _>(""))
        .ok()
        .and_then(|command| epic_launcher(&command));
    let default = env::var_os("ProgramFiles(x86)").map(|base| {
        PathBuf::from(base).join(r"Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe")
    });
    let launcher = registered
        .into_iter()
        .chain(default)
        .find(|exe| drive_path(exe) && exe.is_file())?;
    Some((launcher, data))
}

/// The quoted .exe at the start of the launcher's `"<exe>" %1` command.
fn epic_launcher(command: &str) -> Option<PathBuf> {
    let exe = PathBuf::from(command.trim_start().strip_prefix('"')?.split_once('"')?.0);
    exe.file_name()?
        .eq_ignore_ascii_case("EpicGamesLauncher.exe")
        .then_some(exe)
}

// Steam writes one quoted key/value pair per line. Older files use numbered
// keys for roots. In newer files numeric app IDs have byte counts as values.
fn steam_library(line: &str) -> Option<PathBuf> {
    let (key, rest) = line.trim().strip_prefix('"')?.split_once('"')?;
    if !key.eq_ignore_ascii_case("path") && key.parse::<u32>().is_err() {
        return None;
    }
    let (value, tail) = rest.trim_start().strip_prefix('"')?.split_once('"')?;
    if !tail.trim().is_empty() && !tail.trim_start().starts_with("//") {
        return None;
    }
    let path = PathBuf::from(value.replace(r"\\", r"\"));
    (drive_path(&path) && !path.components().any(|c| c == Component::ParentDir)).then_some(path)
}

pub(crate) fn steam_retroarch(roots: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    steam_libraries(roots)
        .into_iter()
        .map(|library| library.join(r"steamapps\common\RetroArch\retroarch.exe"))
        .collect()
}

/// Every Steam library: each client folder, then the ones its
/// libraryfolders.vdf lists, once each.
pub(crate) fn steam_libraries(roots: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let key = |root: &Path| crate::library::key(root).trim_end_matches('\\').to_owned();
    let mut seen = std::collections::HashSet::new();
    let mut paths = Vec::new();
    let mut add = |root: &Path| {
        if seen.insert(key(root)) {
            paths.push(root.to_owned());
        }
    };
    let mut clients = std::collections::HashSet::new();
    for root in roots {
        if !drive_path(&root) || !clients.insert(key(&root)) {
            continue;
        }
        add(&root);
        let Ok(file) = fs::File::open(root.join("steamapps/libraryfolders.vdf"))
            .or_else(|_| fs::File::open(root.join("config/libraryfolders.vdf")))
        else {
            continue;
        };
        let mut text = String::new();
        if file.take(4 * 1024 * 1024).read_to_string(&mut text).is_ok() {
            for path in text.lines().filter_map(steam_library).take(64) {
                add(&path);
            }
        }
    }
    paths
}

pub(crate) fn portable_roots(base: &Path) -> impl Iterator<Item = PathBuf> {
    [
        "Emulators",
        "Games/Emulators",
        "Emulation/Emulators",
        "PortableApps",
        "RetroArch",
        "RetroArch-Win64",
    ]
    .into_iter()
    .map(|name| base.join(name))
}

// Suppress "insert a disk" dialogs only on this worker, including if media
// is ejected between enumerating drives and walking a game directory.
pub fn without_media_dialogs<T>(work: impl FnOnce() -> T) -> T {
    struct Restore(u32);
    impl Drop for Restore {
        fn drop(&mut self) {
            // SAFETY: restore the calling thread's previous mode on the same thread.
            unsafe { SetThreadErrorMode(self.0, std::ptr::null_mut()) };
        }
    }
    // SAFETY: these operations only access the current thread's error mode.
    let prev = unsafe { GetThreadErrorMode() };
    let mode = prev | SEM_FAILCRITICALERRORS;
    let _restore = if prev != mode && unsafe { SetThreadErrorMode(mode, std::ptr::null_mut()) } != 0
    {
        Some(Restore(prev))
    } else {
        None
    };
    work()
}

fn media_ready(root: &[u16; 4]) -> bool {
    use std::ptr::null_mut;
    // SAFETY: drive_roots supplies a terminated drive root. All outputs are optional.
    unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        ) != 0
    }
}

fn drive_roots(
    mask: u32,
    kind: impl Fn(&[u16; 4]) -> u32,
    ready: impl Fn(&[u16; 4]) -> bool,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut fixed = Vec::new();
    let mut removable = Vec::new();
    for (index, drive) in ('A'..='Z').enumerate() {
        if mask & (1 << index) == 0 {
            continue;
        }
        let root = PathBuf::from(format!("{drive}:\\"));
        let wide = [drive as u16, 58, 92, 0];
        match kind(&wide) {
            DRIVE_FIXED => fixed.extend(portable_roots(&root)),
            DRIVE_REMOVABLE if ready(&wide) => removable.extend(portable_roots(&root)),
            _ => {}
        }
    }
    (fixed, removable)
}

pub fn search_roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Some(home) = dirs::home_dir() {
        roots.extend(portable_roots(&home));
    }
    // SAFETY: no inputs to GetLogicalDrives. Each root is null-terminated.
    let (fixed, removable) = drive_roots(
        unsafe { GetLogicalDrives() },
        |root| unsafe { GetDriveTypeW(root.as_ptr()) },
        media_ready,
    );
    roots.extend(fixed);
    if let Some(local) = dirs::data_local_dir() {
        roots.push(local.join("Programs"));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = env::var_os(var) {
            roots.push(dir.into());
        }
    }
    roots.extend(removable);
    roots
}

pub(crate) fn drive_path(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    matches!(prefix.kind(), Prefix::Disk(_)) && path.is_absolute()
}

fn memory_stick(marker: &Path) -> Option<PathBuf> {
    let mut line = String::new();
    BufReader::new(fs::File::open(marker).ok()?.take(2048))
        .read_line(&mut line)
        .ok()?;
    if line.len() >= 2048 {
        return None;
    }
    let path = PathBuf::from(
        line.trim_start_matches('\u{feff}')
            .trim_end_matches(['\r', '\n']),
    );
    drive_path(&path).then_some(path)
}

pub(crate) fn settings(id: &str, dir: &Path) -> Option<PathBuf> {
    let docs = |name: &str| dirs::document_dir().map(|d| d.join(name));
    let roaming = |name: &str| dirs::data_dir().map(|d| d.join(name));
    match id {
        "snes9x" => ["snes9x.conf", "snes9x.cfg"]
            .map(|name| dir.join(name))
            .into_iter()
            .find(|path| path.is_file()),
        "ppsspp" => {
            let marker = dir.join("installed.txt");
            let base = if marker.is_file() {
                memory_stick(&marker)
            } else {
                Some(dir.join("memstick"))
            };
            base.map(|root| root.join("PSP/SYSTEM/ppsspp.ini"))
                .filter(|path| path.is_file())
                .or_else(|| docs("PPSSPP/PSP/SYSTEM/ppsspp.ini"))
        }
        "dolphin" => {
            let key = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(r"Software\Dolphin Emulator")
                .ok();
            let portable = key
                .as_ref()
                .and_then(|k| k.get_value::<u32, _>("LocalUserConfig").ok())
                .unwrap_or(0)
                != 0;
            let root = if portable || dir.join("portable.txt").is_file() {
                dir.join("User")
            } else {
                key.and_then(|k| k.get_value::<String, _>("UserConfigPath").ok())
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .or_else(|| docs("Dolphin Emulator").filter(|p| p.is_dir()))
                    .or_else(|| roaming("Dolphin Emulator"))?
            };
            Some(root.join("Config/Dolphin.ini"))
        }
        "duckstation" => {
            let root = if dir.join("portable.txt").is_file() || dir.join("settings.ini").is_file() {
                dir.to_owned()
            } else {
                docs("DuckStation")
                    .filter(|p| p.is_dir())
                    .or_else(|| dirs::data_local_dir().map(|p| p.join("DuckStation")))?
            };
            Some(root.join("settings.ini"))
        }
        "pcsx2" => {
            let root = if dir.join("portable.ini").is_file() || dir.join("portable.txt").is_file() {
                dir.to_owned()
            } else {
                docs("PCSX2")?
            };
            Some(root.join("inis/PCSX2.ini"))
        }
        "cemu" => [
            Some(dir.join("portable/settings.xml")),
            roaming("Cemu/settings.xml"),
            Some(dir.join("settings.xml")),
        ]
        .into_iter()
        .flatten()
        .find(|p| p.is_file()),
        _ => None,
    }
}

pub fn folders(id: &str, dir: &Path) -> Vec<(PathBuf, bool)> {
    let mut paths = Vec::new();
    if let Some(file) = settings(id, dir)
        && file.metadata().is_ok_and(|m| m.len() <= 4 * 1024 * 1024)
        && let Ok(text) = fs::read_to_string(file)
    {
        paths = parse(id, text.trim_start_matches('\u{feff}'));
        if matches!(id, "snes9x" | "ppsspp") {
            paths.retain_mut(|(path, _)| {
                if id == "snes9x" && path.is_relative() {
                    let mut relative = PathBuf::new();
                    for part in path.components() {
                        match part {
                            Component::Normal(name) => relative.push(name),
                            Component::CurDir => {}
                            _ => return false,
                        }
                    }
                    *path = dir.join(relative);
                }
                // Ignore pinned URLs, network shares, device paths and entire drives.
                drive_path(path) && path.file_name().is_some() && path.is_dir()
            });
        }
        paths.retain(|(path, _)| path.is_absolute());
    }
    for folder in ["roms", "games"] {
        let path = dir.join(folder);
        if path.is_dir() {
            paths.push((path, true));
        }
    }
    paths
}

fn snes9x_value(value: &str) -> String {
    // A single hash starts a comment. Two hashes encode a literal hash.
    let mut chars = value.chars().peekable();
    let mut result = String::new();
    while let Some(c) = chars.next() {
        if c == '#' && chars.next_if_eq(&'#').is_none() {
            break;
        }
        result.push(c);
    }
    result
}

pub fn parse(id: &str, text: &str) -> Vec<(PathBuf, bool)> {
    let mut paths = vec![];
    if id == "cemu" {
        if let Ok(doc) = roxmltree::Document::parse(text) {
            for entry in doc.descendants().filter(|n| {
                n.has_tag_name("Entry") && n.parent().is_some_and(|p| p.has_tag_name("GamePaths"))
            }) {
                if let Some(path) = entry.text() {
                    paths.push((PathBuf::from(path.trim()), true));
                }
            }
        }
        return paths;
    }
    let expected = match id {
        "dolphin" => "general",
        "ppsspp" => "pinnedpaths",
        "snes9x" => r"settings\win\files",
        "duckstation" | "pcsx2" => "gamelist",
        _ => return paths,
    };
    let mut inside = false;
    let mut recursive = false;
    for line in text.lines().map(str::trim) {
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            inside = section.trim().eq_ignore_ascii_case(expected);
        } else if inside && let Some((key, value)) = line.split_once('=') {
            let key = key.trim().to_ascii_lowercase();
            if id == "snes9x" {
                if key == "dir:roms" {
                    let value = snes9x_value(value);
                    let value = value.trim().trim_matches('"');
                    if !value.is_empty() {
                        paths.push((PathBuf::from(value), true));
                    }
                }
                continue;
            }
            let value = value.trim().trim_matches('"');
            if value.is_empty() {
                continue;
            }
            if id == "ppsspp" {
                if key
                    .strip_prefix("path")
                    .is_some_and(|n| n.parse::<usize>().is_ok())
                {
                    paths.push((PathBuf::from(value), true));
                }
            } else if id == "dolphin" {
                if key == "recursiveisopaths" {
                    recursive = value.eq_ignore_ascii_case("true");
                }
                if key
                    .strip_prefix("isopath")
                    .is_some_and(|s| s.parse::<usize>().is_ok())
                {
                    paths.push((PathBuf::from(value), false));
                }
            } else if matches!(key.as_str(), "paths" | "recursivepaths") {
                paths.push((PathBuf::from(value), key == "recursivepaths"));
            }
        }
    }
    if recursive {
        for (_, recurse) in &mut paths {
            *recurse = true;
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epic_launcher_is_the_quoted_exe_of_its_link_command() {
        let exe = r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe";
        assert_eq!(epic_launcher(&format!(r#""{exe}" %1"#)), Some(exe.into()));
        for command in [
            &format!("{exe} %1"),
            r#""C:\Windows\cmd.exe" /c %1"#,
            r#"""#,
        ] {
            assert_eq!(epic_launcher(command), None, "{command}");
        }
    }

    #[test]
    fn steam_finds_secondary_libraries_and_ignores_non_library_values() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("steamapps")).unwrap();
        fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            r#""libraryfolders"
            {
                "0"
                {
                    "path"  "D:\\Steam Library"
                    "apps"
                    {
                        "1118310" "3291234"
                    }
                }
                "1"  "E:\\Games"
                "path" "d:/steam library/"
                "path" "\\\\server\\Games"
                "path" "C:\\Games\\..\\Other"
                "path" "relative"
                "label" "F:\\Games"
                "path" "G:\\Truncated
            }"#,
        )
        .unwrap();
        let exe = r"steamapps\common\RetroArch\retroarch.exe";
        assert_eq!(
            steam_retroarch([root.to_owned(), root.to_owned()]),
            [
                root.join(exe),
                Path::new(r"D:\Steam Library").join(exe),
                Path::new(r"E:\Games").join(exe),
            ]
        );
    }

    #[test]
    fn empty_reader_is_skipped_and_error_mode_restored() {
        // SAFETY: reads the current thread's mode, without changing it.
        let mode = || unsafe { GetThreadErrorMode() };
        let before = mode();
        let (fixed, removable) = without_media_dialogs(|| {
            drive_roots(
                0b1101,
                |root| match root[0] as u8 {
                    b'A' | b'D' => DRIVE_REMOVABLE,
                    b'C' => DRIVE_FIXED,
                    _ => panic!("queried a missing drive"),
                },
                |root| {
                    assert_ne!(mode() & SEM_FAILCRITICALERRORS, 0);
                    match root[0] as u8 {
                        b'A' => false,
                        b'D' => true,
                        _ => panic!("probed a fixed drive"),
                    }
                },
            )
        });
        assert_eq!(mode(), before);
        assert_eq!(fixed, portable_roots(Path::new(r"C:\")).collect::<Vec<_>>());
        assert_eq!(
            removable,
            portable_roots(Path::new(r"D:\")).collect::<Vec<_>>()
        );
    }

    #[test]
    fn ppsspp_reads_the_first_line_of_a_custom_memory_stick_marker() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let marker = root.join("installed.txt");
        let stick = root.join("PSP 保存");
        let ini = stick.join("PSP/SYSTEM/ppsspp.ini");
        let games = root.join("Collection");
        fs::create_dir_all(&games).unwrap();
        fs::create_dir_all(ini.parent().unwrap()).unwrap();
        fs::write(&marker, format!("\u{feff}{}\r\nignored", stick.display())).unwrap();
        fs::write(&ini, format!("[PinnedPaths]\nPath0={}", games.display())).unwrap();
        assert_eq!(settings("ppsspp", root), Some(ini));
        assert_eq!(folders("ppsspp", root), [(games, true)]);
        for invalid in ["", r"..\Other", r"\\server\share", r"\\?\C:\Data"] {
            fs::write(&marker, invalid).unwrap();
            assert!(memory_stick(&marker).is_none());
        }
    }
}
