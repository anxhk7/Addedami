//! Installed Steam games, read from the files the Steam client keeps on disk,
//! and store covers for PC games added by hand.
use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Steamworks Common Redistributables are installed with games, not one.
/// Steam's RetroArch is already found as an emulator.
const NOT_GAMES: &[u32] = &[228980, 1118310];

/// Steam's public store search; the game's name follows.
pub const SEARCH: &str = "https://store.steampowered.com/api/storesearch/?l=english&cc=US&term=";
pub const COVERS: &str = "https://shared.steamstatic.com/store_item_assets/steam/apps/";

/// A game's name as it is searched and compared: lowercase ASCII words.
/// The search finds "baldurs gate" but not "baldur s gate", and file names
/// often lack accents.
pub fn title(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .chars()
        // Apostrophes, and accents stored apart from their letter.
        .filter(|c| !matches!(c, '\'' | '’' | '\u{300}'..='\u{36f}'))
        .map(|c| match c {
            'à'..='å' | 'ā' => 'a',
            'ç' => 'c',
            'è'..='ë' | 'ē' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' => 'n',
            'ò'..='ö' | 'ø' | 'ō' => 'o',
            'ù'..='ü' | 'ū' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect();
    crate::providers::words(&plain)
}

/// Covers of the search results with exactly this `title`, spaces aside.
/// Anything looser would pick sequels, soundtracks and other games. Steam can
/// list a name twice, and older apps may have no tall cover.
pub fn covers(results: &serde_json::Value, wanted: &str) -> Vec<String> {
    let squashed = |title: &str| title.replace(' ', "");
    let wanted = squashed(wanted);
    let items = results["items"].as_array().filter(|_| !wanted.is_empty());
    items
        .into_iter()
        .flatten()
        .filter(|item| {
            item["type"] == "app"
                && item["name"]
                    .as_str()
                    .is_some_and(|name| squashed(&title(name)) == wanted)
        })
        .filter_map(|item| item["id"].as_u64())
        .take(3)
        .map(|id| format!("{COVERS}{id}/library_600x900.jpg"))
        .collect()
}

pub struct App {
    pub id: u32,
    pub name: String,
    /// `steamapps\common\<installdir>`, which keys the game's edits and cover.
    pub folder: PathBuf,
}

pub struct Art {
    pub covers: Vec<PathBuf>,
    pub icon: Option<PathBuf>,
}

/// The quoted value of `key` on one line of Steam's KeyValues text, unescaped.
fn pair(line: &str, key: &str) -> Option<String> {
    let (name, rest) = line.strip_prefix('"')?.split_once('"')?;
    if !name.eq_ignore_ascii_case(key) {
        return None;
    }
    let mut chars = rest.trim_start().strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?),
            '"' => return Some(out),
            c => out.push(c),
        }
    }
    None
}

/// `key` directly inside the manifest's `"AppState" { }` block. Nested
/// blocks such as UserConfig reuse names like "name".
fn value(text: &str, key: &str) -> Option<String> {
    let mut depth = 0u32;
    for line in text.lines().map(str::trim) {
        match line {
            "{" => depth += 1,
            "}" => depth = depth.saturating_sub(1),
            _ if depth == 1 => {
                if let Some(value) = pair(line, key) {
                    return Some(value);
                }
            }
            _ => {}
        }
    }
    None
}

/// Steam sets this flag once a game is fully installed and keeps it while
/// an update downloads. A first download already has its folder.
const FULLY_INSTALLED: u32 = 4;

fn manifest(text: &str) -> Option<(u32, String, String)> {
    if let Some(flags) = value(text, "StateFlags")
        && flags.parse::<u32>().ok()? & FULLY_INSTALLED == 0
    {
        return None;
    }
    let id = value(text, "appid")?.parse().ok()?;
    let name = value(text, "name")?.trim().to_owned();
    let dir = value(text, "installdir")?.trim().to_owned();
    // Joined onto steamapps\common, so it must be one folder name, not a path.
    let folder = !dir.is_empty() && !dir.contains(['\\', '/', ':']) && dir != "." && dir != "..";
    (!name.is_empty() && folder).then_some((id, name, dir))
}

pub(crate) fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(1024 * 1024)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// The games installed in these libraries, from each `appmanifest_<id>.acf`.
/// A manifest whose folder is gone is an unfinished or removed install.
pub fn installed(libraries: &[PathBuf]) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = vec![];
    for library in libraries {
        let steamapps = library.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten().take(10_000) {
            let file = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                continue;
            }
            let Some((id, name, dir)) = read(&entry.path()).as_deref().and_then(manifest) else {
                continue;
            };
            let folder = steamapps.join("common").join(dir);
            if !NOT_GAMES.contains(&id) && folder.is_dir() && seen.insert(id) {
                apps.push(App { id, name, folder });
            }
        }
    }
    apps
}

/// The grid folder of every Steam account on the PC, where Set Custom
/// Artwork saves its images.
pub fn grids(client: &Path) -> Vec<PathBuf> {
    fs::read_dir(client.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path().join(r"config\grid"))
        .collect()
}

pub(crate) fn newest_first(mut found: Vec<(SystemTime, PathBuf)>) -> impl Iterator<Item = PathBuf> {
    found.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    found.into_iter().map(|(_, path)| path)
}

pub(crate) fn modified(path: PathBuf) -> Option<(SystemTime, PathBuf)> {
    Some((path.metadata().ok()?.modified().ok()?, path))
}

/// Covers best first: art the user set in Steam (newest account first), then
/// the portrait Steam cached, in the app's library cache folder or, in newer
/// clients, one folder down, newest first since old ones stay behind after
/// Steam refreshes its art; then the flat cache older clients wrote. The
/// icon is the newest `<sha1>.jpg` in the folder, else the flat one.
pub fn art(client: &Path, grids: &[PathBuf], id: u32) -> Art {
    let custom = grids
        .iter()
        .flat_map(|grid| ["png", "jpg"].map(|ext| grid.join(format!("{id}p.{ext}"))))
        .filter(|path| path.is_file())
        .filter_map(modified)
        .collect();
    let flat = client.join(r"appcache\librarycache");
    let cache = flat.join(id.to_string());
    let (mut folders, mut icons) = (vec![], vec![]);
    for entry in fs::read_dir(&cache)
        .into_iter()
        .flatten()
        .flatten()
        .take(256)
    {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders.extend(modified(entry.path()));
        } else if name.len() == 44
            && name.ends_with(".jpg")
            && name[..40].bytes().all(|b| b.is_ascii_hexdigit())
        {
            icons.extend(modified(entry.path()));
        }
    }
    let folders: Vec<_> = std::iter::once(cache)
        .chain(newest_first(folders))
        .collect();
    let cached = folders.iter().flat_map(|folder| {
        ["library_600x900.jpg", "library_capsule.jpg"].map(|name| folder.join(name))
    });
    Art {
        covers: newest_first(custom)
            .chain(cached)
            .chain([flat.join(format!("{id}_library_600x900.jpg"))])
            .collect(),
        icon: newest_first(icons)
            .next()
            .or_else(|| Some(flat.join(format!("{id}_icon.jpg"))).filter(|p| p.is_file())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    // Steam's layout: a nested block that reuses "name" comes first.
    fn acf(id: &str, name: &str, dir: &str, flags: &str) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"UserConfig\"\n\t{{\n\t\t\"name\"\t\t\"other\"\n\t}}\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{dir}\"\n}}\n"
        )
    }

    #[test]
    fn manifests_need_an_id_a_name_one_folder_name_and_a_finished_install() {
        assert_eq!(
            manifest(&acf("620", r#"Portal \"2\""#, "Portal 2", "4")),
            Some((620, r#"Portal "2""#.into(), "Portal 2".into()))
        );
        // Installed with an update pending, and an old manifest without flags.
        assert!(manifest(&acf("620", "Portal 2", "Portal 2", "1030")).is_some());
        assert!(
            manifest(
                &acf("620", "Portal 2", "Portal 2", "4").replace("\t\"StateFlags\"\t\t\"4\"\n", "")
            )
            .is_some()
        );
        // Downloading for the first time.
        assert_eq!(manifest(&acf("620", "Portal 2", "Portal 2", "1026")), None);
        assert_eq!(manifest(&acf("62x", "Portal 2", "Portal 2", "4")), None);
        assert_eq!(manifest(&acf("620", "", "Portal 2", "4")), None);
        for dir in ["..", r"..\\Windows", "C:", "a/b", ""] {
            assert_eq!(manifest(&acf("620", "Portal 2", dir, "4")), None, "{dir}");
        }
    }

    #[test]
    fn installed_games_skip_tools_missing_folders_and_repeats() {
        let dir = tempfile::tempdir().unwrap();
        let (one, two) = (dir.path().join("Steam"), dir.path().join("Library"));
        let manifest = |library: &Path, id: &str, name: &str| {
            write(
                &library.join(format!(r"steamapps\appmanifest_{id}.acf")),
                &acf(id, name, name, "4"),
            );
            fs::create_dir_all(library.join(r"steamapps\common").join(name)).unwrap();
        };
        manifest(&one, "620", "Portal 2");
        manifest(&one, "228980", "Steamworks Common Redistributables");
        manifest(&one, "1118310", "RetroArch");
        manifest(&one, "70", "Half-Life");
        fs::remove_dir(one.join(r"steamapps\common\Half-Life")).unwrap();
        manifest(&two, "620", "Portal 2");
        manifest(&two, "400", "Portal");
        let mut apps = installed(&[one.clone(), two.clone()]);
        apps.sort_by_key(|app| app.id);
        let found: Vec<_> = apps.iter().map(|a| (a.id, a.name.as_str())).collect();
        assert_eq!(found, [(400, "Portal"), (620, "Portal 2")]);
        assert_eq!(apps[1].folder, one.join(r"steamapps\common\Portal 2"));
    }

    #[test]
    fn art_prefers_custom_covers_then_the_newest_cache() {
        let dir = tempfile::tempdir().unwrap();
        let client = dir.path();
        let pause = || std::thread::sleep(Duration::from_millis(20));
        let older = client.join(r"userdata\1\config\grid\620p.png");
        let newer = client.join(r"userdata\2\config\grid\620p.jpg");
        let cache = client.join(r"appcache\librarycache\620");
        let old_icon = cache.join(format!("{}.jpg", "a".repeat(40)));
        let icon = cache.join(format!("{}.jpg", "b".repeat(40)));
        for file in [&older, &old_icon, &cache.join(r"old\library_capsule.jpg")] {
            write(file, "x");
        }
        pause();
        for file in [&newer, &icon, &cache.join(r"new\library_capsule.jpg")] {
            write(file, "x");
        }
        let art = art(client, &grids(client), 620);
        assert_eq!(art.icon, Some(icon));
        assert_eq!(
            art.covers,
            [
                newer,
                older,
                cache.join("library_600x900.jpg"),
                cache.join("library_capsule.jpg"),
                cache.join(r"new\library_600x900.jpg"),
                cache.join(r"new\library_capsule.jpg"),
                cache.join(r"old\library_600x900.jpg"),
                cache.join(r"old\library_capsule.jpg"),
                client.join(r"appcache\librarycache\620_library_600x900.jpg"),
            ]
        );
    }

    #[test]
    fn art_falls_back_to_the_flat_cache_icon() {
        let dir = tempfile::tempdir().unwrap();
        let icon = dir.path().join(r"appcache\librarycache\620_icon.jpg");
        assert_eq!(art(dir.path(), &[], 620).icon, None);
        write(&icon, "x");
        assert_eq!(art(dir.path(), &[], 620).icon, Some(icon));
    }
}
