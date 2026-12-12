//! Discover cores without loading DLLs. The .info file can narrow our catalog,
//! never add arbitrary file types, command arguments or executable paths.
use crate::{catalog, config};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Core {
    pub path: PathBuf,
    pub name: String,
    pub id: String,
    pub native_playlist: bool,
    pub formats: Vec<(&'static str, &'static str)>,
}

impl Core {
    pub fn accepts(&self, system: &str, path: &Path) -> bool {
        if catalog::playlist(path) && !self.native_playlist {
            return false;
        }
        catalog::format(path).is_some_and(|ext| {
            self.formats
                .iter()
                .any(|&(s, f)| s == system && f.eq_ignore_ascii_case(ext))
        })
    }

    pub fn check(&self, exe: &Path) -> Result<(), String> {
        let dirs = Directories::read(exe);
        if self.path.parent() != Some(&dirs.cores)
            || !self.path.symlink_metadata().is_ok_and(|m| m.is_file())
            || dirs.core(&self.path).is_none_or(|c| {
                c.id != self.id
                    || c.formats != self.formats
                    || c.native_playlist != self.native_playlist
            })
        {
            return Err(format!(
                "RetroArch core missing or changed at {}. Scan again and check the match.",
                self.path.display()
            ));
        }
        Ok(())
    }
}

type Values = HashMap<String, String>;

fn read_text(path: &Path, limit: usize) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(limit as u64 + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() <= limit).then_some(text)
}

fn values(path: &Path) -> Option<Values> {
    let text = read_text(path, 1024 * 1024)?;
    let mut result = Values::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((key, raw)) = line.trim().split_once('=') else {
            continue;
        };
        let raw = raw.trim();
        let value = if let Some(s) = raw.strip_prefix('"') {
            let Some((s, _)) = s.split_once('"') else {
                continue;
            };
            s
        } else {
            raw.split('#').next().unwrap_or_default().trim()
        };
        result.insert(key.trim().to_ascii_lowercase(), value.to_owned());
    }
    Some(result)
}

pub struct Directories {
    pub cores: PathBuf,
    info: PathBuf,
    playlists: PathBuf,
}

pub struct CoreFormat {
    pub system: &'static str,
    pub ext: &'static str,
    pub index: usize,
}

fn preferred(system: &str) -> &'static [&'static str] {
    match system {
        "gb" | "gbc" => &["gambatte", "sameboy", "mgba"],
        "gba" => &["mgba", "vbam", "gpsp"],
        "nes" => &["nestopia", "fceumm", "mesen"],
        "snes" => &["snes9x", "snes9x2010", "bsnes"],
        "n64" => &["mupen64plus_next", "parallel_n64"],
        "nds" => &["melondsds", "melonds", "desmume"],
        "ps1" => &[
            "pcsx_rearmed",
            "swanstation",
            "mednafen_psx",
            "mednafen_psx_hw",
        ],
        "genesis" => &["genesis_plus_gx", "picodrive"],
        _ => &[],
    }
}

#[derive(serde::Deserialize)]
struct Playlist {
    default_core_path: String,
}

impl Directories {
    pub fn read(exe: &Path) -> Self {
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
        Self::with_appdata(exe, roaming.as_deref())
    }

    fn with_appdata(exe: &Path, roaming: Option<&Path>) -> Self {
        let base = exe.parent().unwrap_or(exe);
        let cfg = values(&base.join("retroarch.cfg"))
            .or_else(|| values(&roaming?.join("retroarch.cfg")))
            .or_else(|| values(&roaming?.join("RetroArch/retroarch.cfg")))
            .unwrap_or_default();
        let resolve = |key: &str, default: &str| {
            let Some(value) = cfg.get(key).filter(|v| !v.is_empty() && *v != "default") else {
                return base.join(default);
            };
            // RetroArch expands :/ relative to its executable on Windows.
            let path = Path::new(
                value
                    .strip_prefix(":/")
                    .or_else(|| value.strip_prefix(":\\"))
                    .unwrap_or(value),
            );
            let path = base.join(path);
            if config::drive_path(&path) && path.file_name().is_some() {
                path
            } else {
                base.join(default)
            }
        };
        Self {
            cores: resolve("libretro_directory", "cores"),
            info: resolve("libretro_info_path", "info"),
            playlists: resolve("playlist_directory", "playlists"),
        }
    }

    pub fn discover(&self) -> (Vec<Core>, Vec<CoreFormat>) {
        let mut cores = Vec::new();
        if let Ok(entries) = self.cores.read_dir() {
            for file in entries.take(4096).flatten() {
                if file.file_type().is_ok_and(|t| t.is_file())
                    && let Some(core) = self.core(&file.path())
                {
                    cores.push(core);
                }
            }
        }
        cores.sort_by(|a, b| a.id.cmp(&b.id));
        // Sort once per scan. A multi-system core can rank differently on each console.
        let defaults = self.playlist_defaults(&cores);
        let mut formats = Vec::new();
        for (index, core) in cores.iter().enumerate() {
            for &(system, ext) in &core.formats {
                formats.push(CoreFormat { system, ext, index });
            }
        }
        formats.sort_by_key(|f| {
            let stem = cores[f.index].id.trim_start_matches("retroarch:");
            if defaults.get(f.system).is_some_and(|id| id == stem) {
                return 0;
            }
            preferred(f.system)
                .iter()
                .position(|&id| id == stem)
                .map_or(usize::MAX, |rank| rank + 1)
        });
        (cores, formats)
    }

    fn playlist_defaults(&self, cores: &[Core]) -> HashMap<&'static str, String> {
        let mut defaults = HashMap::new();
        if cores.len() < 2 {
            return defaults;
        }
        let Ok(entries) = self.playlists.read_dir() else {
            return defaults;
        };
        for file in entries.take(4096).flatten() {
            let path = file.path();
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lpl"))
                || !file.file_type().is_ok_and(|t| t.is_file())
            {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let &[system] = systems_for(name) else {
                continue;
            };
            // Ignore short .info aliases and avoid parsing large libraries when
            // there's no choice to make for this console.
            if !name.contains(" - ")
                || cores
                    .iter()
                    .filter(|c| c.formats.iter().any(|&(s, _)| s == system))
                    .nth(1)
                    .is_none()
            {
                continue;
            }
            let Some(text) = read_text(&path, 16 * 1024 * 1024) else {
                continue;
            };
            let Ok(list) = serde_json::from_str::<Playlist>(text.trim_start_matches('\u{feff}'))
            else {
                continue;
            };
            // Only rank already discovered cores. Never open a DLL named by a playlist.
            if let Some(file) = Path::new(&list.default_core_path).file_name()
                && let Some(stem) = file
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .strip_suffix("_libretro.dll")
            {
                defaults.insert(system, stem.to_owned());
            }
        }
        defaults
    }

    fn core(&self, path: &Path) -> Option<Core> {
        let filename = path.file_name()?.to_str()?.to_ascii_lowercase();
        let stem = filename.strip_suffix("_libretro.dll")?;
        if stem.is_empty()
            || !stem
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return None;
        }
        let mut info = self.info.join(&filename).with_extension("info");
        if !info.is_file() {
            info = path.with_extension("info");
        }
        let (name, systems, exts) = if info.is_file() {
            let metadata = values(&info)?;
            let name = metadata
                .get("corename")
                .or_else(|| metadata.get("display_name"))
                .filter(|n| !n.is_empty() && n.len() <= 100 && !n.chars().any(char::is_control))
                .cloned()
                .unwrap_or_else(|| stem.into());
            let mut systems = Vec::new();
            for field in ["database", "systemid"] {
                if let Some(list) = metadata.get(field) {
                    for s in list
                        .split('|')
                        .flat_map(|id| systems_for(id.trim()))
                        .copied()
                    {
                        if !systems.contains(&s) {
                            systems.push(s);
                        }
                    }
                }
                if !systems.is_empty() {
                    break;
                }
            }
            if systems.is_empty()
                && !metadata.contains_key("database")
                && !metadata.contains_key("systemid")
            {
                systems.extend(fallback(stem)?.0);
            }
            (
                name,
                systems,
                metadata.get("supported_extensions")?.to_ascii_lowercase(),
            )
        } else {
            let (systems, formats) = fallback(stem)?;
            (stem.into(), systems.to_vec(), formats.into())
        };
        let mut formats = Vec::new();
        let supports = |ext| exts.split('|').any(|s| s.trim() == ext);
        for system in systems {
            let start = formats.len();
            for ext in catalog::formats(system).filter(|&ext| ext != "m3u" && supports(ext)) {
                formats.push((system, ext));
            }
            // A core without native M3U support can still start a selected
            // disc. Matching checks every disc in the playlist.
            if formats.len() > start && catalog::DISC_SYSTEMS.contains(&system) {
                formats.push((system, "m3u"));
            }
        }
        if formats.is_empty() {
            return None;
        }
        Some(Core {
            name,
            path: path.to_owned(),
            id: format!("retroarch:{stem}"),
            native_playlist: supports("m3u"),
            formats,
        })
    }
}

// Libretro database names describe all supported consoles. systemid is a
// fallback for older .info files. Shared extensions alone cannot identify a disc.
fn systems_for(id: &str) -> &'static [&'static str] {
    match id {
        "Nintendo - Nintendo Entertainment System"
        | "Nintendo - Family Computer Disk System"
        | "nes" => &["nes"],
        "Nintendo - Super Nintendo Entertainment System" | "super_nes" => &["snes"],
        "Nintendo - Nintendo 64" | "nintendo_64" => &["n64"],
        "Nintendo - Game Boy" => &["gb"],
        "Nintendo - Game Boy Color" => &["gbc"],
        "Nintendo - Game Boy Advance" => &["gba"],
        "game_boy" => &["gb", "gbc"],
        "game_boy_advance" => &["gb", "gbc", "gba"],
        "Nintendo - Nintendo DS" | "nds" => &["nds"],
        "Nintendo - Nintendo 3DS" | "3ds" => &["n3ds"],
        "Nintendo - GameCube" | "gamecube" => &["gamecube"],
        "Nintendo - Wii" | "wii" => &["wii"],
        "Sony - PlayStation" | "playstation" => &["ps1"],
        "Sony - PlayStation 2" | "playstation2" => &["ps2"],
        "Sony - PlayStation Portable" | "playstation_portable" => &["psp"],
        "Sega - Mega Drive - Genesis" | "mega_drive" => &["genesis"],
        "Sega - Saturn" | "sega_saturn" => &["saturn"],
        "Sega - Dreamcast" | "dreamcast" => &["dreamcast"],
        "Atari - 2600" | "atari_2600" => &["atari2600"],
        "Atari - 5200" | "atari_5200" => &["atari5200"],
        "Atari - 7800" | "atari_7800" => &["atari7800"],
        "Atari - Jaguar" | "atari_jaguar" => &["jaguar"],
        "Microsoft - Xbox" => &["xbox"],
        _ => &[],
    }
}

// Portable installs sometimes ship cores without the matching info bundle.
// Restrict those to known filenames and conservative formats.
fn fallback(stem: &str) -> Option<(&'static [&'static str], &'static str)> {
    Some(match stem {
        "mgba" | "vbam" => (&["gb", "gbc", "gba"], "gb|gbc|gba"),
        "vba_next" | "gpsp" => (&["gba"], "gba"),
        "gambatte" | "sameboy" => (&["gb", "gbc"], "gb|gbc"),
        "fceumm" | "nestopia" | "mesen" => (&["nes"], "nes|fds"),
        "snes9x" | "snes9x2010" | "snes9x2005" | "bsnes" | "mesen-s" => (&["snes"], "sfc|smc"),
        "mupen64plus_next" | "parallel_n64" => (&["n64"], "n64|z64|v64"),
        "melonds" | "melondsds" | "desmume" => (&["nds"], "nds"),
        "genesis_plus_gx" | "picodrive" => (&["genesis"], "md|gen|smd"),
        "swanstation" | "beetle_psx" | "mednafen_psx" | "mednafen_psx_hw" | "pcsx_rearmed" => {
            (&["ps1"], "cue|chd|pbp|m3u")
        }
        "ppsspp" => (&["psp"], "iso|cso|pbp|chd"),
        "flycast" => (&["dreamcast"], "gdi|chd|cdi|m3u"),
        "dolphin" => (&["gamecube", "wii"], "iso|gcm|wbfs|gcz|rvz"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_config_prefers_portable_then_roaming_then_subfolder() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let roaming = base.join("AppData");
        let exe = base.join("retroarch.exe");
        let read = || Directories::with_appdata(&exe, Some(&roaming));
        assert_eq!(read().cores, base.join("cores"));
        fs::create_dir_all(roaming.join("RetroArch")).unwrap();
        fs::write(
            roaming.join("RetroArch/retroarch.cfg"),
            r#"libretro_directory = ":\Other""#,
        )
        .unwrap();
        assert_eq!(read().cores, base.join("Other"));
        fs::write(
            roaming.join("retroarch.cfg"),
            "libretro_directory = \":/Shared\"\nlibretro_info_path = \":/Metadata\"",
        )
        .unwrap();
        assert_eq!(read().cores, base.join("Shared"));
        assert_eq!(read().info, base.join("Metadata"));
        fs::write(base.join("retroarch.cfg"), []).unwrap();
        assert_eq!(read().cores, base.join("cores"));
        assert_eq!(read().info, base.join("info"));
    }
}
