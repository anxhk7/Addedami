use std::{
    env, fs,
    path::{Path, PathBuf},
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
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
                if let Ok(icon) = key
                    .open_subkey(name)
                    .and_then(|k| k.get_value::<String, _>("DisplayIcon"))
                {
                    let file = icon
                        .rsplit_once(',')
                        .filter(|(_, suffix)| suffix.trim().parse::<i32>().is_ok())
                        .map_or(icon.as_str(), |(file, _)| file);
                    paths.push(PathBuf::from(file.trim().trim_matches('"')));
                }
            }
        }
    }
    paths.sort();
    paths
}

pub fn search_roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Some(home) = dirs::home_dir() {
        roots.extend([home.join("Emulators"), home.join("Games/Emulators")]);
    }
    use windows_sys::Win32::{
        Storage::FileSystem::GetDriveTypeW, System::WindowsProgramming::DRIVE_FIXED,
    };
    for drive in 'A'..='Z' {
        let root = PathBuf::from(format!("{drive}:\\"));
        let wide = [drive as u16, 58, 92, 0];
        // SAFETY: wide is a null-terminated drive root, valid for the duration of the call.
        if unsafe { GetDriveTypeW(wide.as_ptr()) } == DRIVE_FIXED {
            roots.extend([root.join("Emulators"), root.join("Games/Emulators")]);
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        roots.push(local.join("Programs"));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = env::var_os(var) {
            roots.push(dir.into());
        }
    }
    roots
}

pub(crate) fn settings(id: &str, dir: &Path) -> Option<PathBuf> {
    let docs = |name: &str| dirs::document_dir().map(|d| d.join(name));
    let roaming = |name: &str| dirs::data_dir().map(|d| d.join(name));
    match id {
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
    let dolphin = id == "dolphin";
    let mut inside = false;
    let mut recursive = false;
    for line in text.lines().map(str::trim) {
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            inside =
                section
                    .trim()
                    .eq_ignore_ascii_case(if dolphin { "general" } else { "gamelist" });
        } else if inside && let Some((key, value)) = line.split_once('=') {
            let value = value.trim().trim_matches('"');
            if value.is_empty() {
                continue;
            }
            let key = key.trim().to_ascii_lowercase();
            if dolphin {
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
