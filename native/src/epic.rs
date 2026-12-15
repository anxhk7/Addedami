//! Installed Epic games, read from the files the Epic Games Launcher keeps in
//! `%ProgramData%\Epic\EpicGamesLauncher\Data`. No sign-in or key is needed.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

/// Only Epic's image CDN, over HTTPS, is trusted for its art.
pub const CDN: &str = "https://cdn1.epicgames.com/";

pub struct App {
    pub name: String,
    /// The install folder, which keys the game's edits and cover.
    pub folder: PathBuf,
    /// The game's .exe inside `folder`, for its icon.
    pub exe: Option<PathBuf>,
    /// The catalog item, which names the game's store art.
    pub item: (String, String),
    /// `namespace%3Aitem%3Aapp`, as the launcher's own shortcuts name it.
    link: String,
}

impl App {
    /// The launcher link that starts the game. Every part is checked to be
    /// letters and digits, so nothing else reaches the command line.
    pub fn launch(&self) -> String {
        format!(
            "com.epicgames.launcher://apps/{}?action=launch&silent=true",
            self.link
        )
    }
}

/// Letters and digits only, so an ID is safe in a link and a file name. At
/// most 50, so `epic-<item>-<crc>` fits a cover cache key.
fn checked(id: &str) -> Option<String> {
    (!id.is_empty() && id.len() <= 50 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| id.to_owned())
}

fn id(manifest: &Value, key: &str) -> Option<String> {
    checked(manifest.get(key)?.as_str()?)
}

/// A finished install of a game. Add-ons (Fortnite's Save the World) share
/// the game's folder and name it as their main game, so they are left out.
fn install(manifest: &Value) -> Option<App> {
    let app = id(manifest, "AppName")?;
    let main = manifest.get("MainGameAppName").and_then(Value::as_str);
    if main.is_some_and(|main| main != app) || manifest["bIsIncompleteInstall"] == true {
        return None;
    }
    let (namespace, item) = (
        id(manifest, "CatalogNamespace")?,
        id(manifest, "CatalogItemId")?,
    );
    let folder = PathBuf::from(manifest.get("InstallLocation")?.as_str()?);
    if !crate::config::drive_path(&folder) || folder.components().any(|c| c == Component::ParentDir)
    {
        return None;
    }
    let exe = manifest
        .get("LaunchExecutable")
        .and_then(Value::as_str)
        .map(Path::new)
        // Only a file inside the game's folder.
        .filter(|exe| {
            !exe.as_os_str().is_empty()
                && exe.components().all(|c| matches!(c, Component::Normal(_)))
        })
        .map(|exe| folder.join(exe));
    let name = manifest
        .get("DisplayName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&app)
        .to_owned();
    Some(App {
        name,
        folder,
        exe,
        link: format!("{namespace}%3A{item}%3A{app}"),
        item: (namespace, item),
    })
}

/// The games installed through the launcher, from each `Manifests\*.item`.
/// A manifest whose folder is gone is a removed install.
pub fn installed(data: &Path) -> Vec<App> {
    let mut seen = HashSet::new();
    let Ok(entries) = fs::read_dir(data.join("Manifests")) else {
        return vec![];
    };
    entries
        .flatten()
        .take(10_000)
        .filter(|entry| {
            Path::new(&entry.file_name())
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("item"))
        })
        .filter_map(|entry| {
            let text = crate::steam::read(&entry.path())?;
            install(&serde_json::from_str(&text).ok()?)
        })
        .filter(|app| app.folder.is_dir() && seen.insert(app.link.clone()))
        .collect()
}

/// Only the fields of a catalog item that name its art.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Item {
    namespace: String,
    id: String,
    #[serde(rename = "keyImages")]
    images: Vec<Image>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Image {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

/// Each catalog item's tall store art (3:4), from `Catalog\catcache.bin`, a
/// base64 JSON array the launcher refreshes. Empty if it won't read.
pub fn covers(data: &Path) -> HashMap<(String, String), String> {
    const LIMIT: u64 = 32 * 1024 * 1024;
    let mut text = vec![];
    let read = fs::File::open(data.join(r"Catalog\catcache.bin"))
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut text));
    if read.is_err() || text.len() as u64 > LIMIT {
        return HashMap::new();
    }
    let items: Vec<Item> = STANDARD
        .decode(text.trim_ascii())
        .ok()
        .and_then(|json| serde_json::from_slice(&json).ok())
        .unwrap_or_default();
    items
        .into_iter()
        .filter_map(|item| {
            let url = item
                .images
                .into_iter()
                .find(|image| image.kind == "DieselGameBoxTall")?
                .url;
            let key = (checked(&item.namespace)?, checked(&item.id)?);
            url.starts_with(CDN).then_some((key, url))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fortnite() -> Value {
        json!({
            "DisplayName": "Fortnite",
            "AppName": "Fortnite",
            "MainGameAppName": "Fortnite",
            "CatalogNamespace": "fn",
            "CatalogItemId": "4fe75bbc5a674f4f9b356b5c90567da5",
            "InstallLocation": r"D:\Epic Games\Fortnite",
            "LaunchExecutable": "FortniteGame/Binaries/Win64/FortniteBootstrapper.exe",
            "bIsIncompleteInstall": false,
        })
    }

    #[test]
    fn manifests_need_ids_a_drive_folder_and_a_finished_install() {
        let app = install(&fortnite()).unwrap();
        assert_eq!(app.name, "Fortnite");
        assert_eq!(
            app.launch(),
            "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true"
        );
        assert_eq!(
            app.exe,
            Some(PathBuf::from(
                r"D:\Epic Games\Fortnite\FortniteGame/Binaries/Win64/FortniteBootstrapper.exe"
            ))
        );
        let with = |key: &str, value: Value| {
            let mut manifest = fortnite();
            manifest[key] = value;
            install(&manifest)
        };
        // An add-on, a first download, and IDs that could change the link.
        assert!(with("AppName", json!("aa31f9e94e844b299ca757d1d0b97a09")).is_none());
        assert!(with("bIsIncompleteInstall", json!(true)).is_none());
        for bad in ["fn?x", "fn&x", "", "fn%3A", &"a".repeat(51)] {
            assert!(with("CatalogNamespace", json!(bad)).is_none(), "{bad}");
        }
        for folder in [r"\\server\share", "Fortnite", "", r"D:\Games\..\Windows"] {
            assert!(with("InstallLocation", json!(folder)).is_none(), "{folder}");
        }
        for exe in [r"..\x.exe", r"C:\x.exe", r"\x.exe", ""] {
            assert_eq!(with("LaunchExecutable", json!(exe)).unwrap().exe, None);
        }
        assert_eq!(with("DisplayName", json!(" ")).unwrap().name, "Fortnite");
    }

    #[test]
    fn installed_games_skip_missing_folders_repeats_and_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let manifests = dir.path().join("Manifests");
        fs::create_dir_all(manifests.join("Pending")).unwrap();
        let game = dir.path().join("Fortnite");
        fs::create_dir(&game).unwrap();
        let mut found = fortnite();
        found["InstallLocation"] = json!(game);
        let mut gone = fortnite();
        gone["AppName"] = json!("Gone");
        gone["MainGameAppName"] = json!("Gone");
        gone["InstallLocation"] = json!(dir.path().join("Gone"));
        for (file, manifest) in [("A.item", &found), ("B.item", &found), ("C.item", &gone)] {
            fs::write(manifests.join(file), manifest.to_string()).unwrap();
        }
        fs::write(manifests.join("D.txt"), found.to_string()).unwrap();
        fs::write(manifests.join("E.item"), "{").unwrap();
        let apps = installed(dir.path());
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].folder, game);
        assert!(installed(&dir.path().join("none")).is_empty());
    }

    #[test]
    fn covers_are_tall_art_on_epics_cdn() {
        let dir = tempfile::tempdir().unwrap();
        let item = |id: &str, url: &str| {
            json!({"namespace": "fn", "id": id, "keyImages": [
                {"type": "DieselGameBox", "url": "https://cdn1.epicgames.com/wide"},
                {"type": "DieselGameBoxTall", "url": url},
            ]})
        };
        let catalog = json!([
            item("a1", "https://cdn1.epicgames.com/item/fn/tall"),
            item("b2", "https://example.com/tall"),
            item("c3", "http://cdn1.epicgames.com/tall"),
        ]);
        let path = dir.path().join(r"Catalog\catcache.bin");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, STANDARD.encode(catalog.to_string())).unwrap();
        let covers = covers(dir.path());
        assert_eq!(covers.len(), 1);
        assert_eq!(
            covers[&("fn".into(), "a1".into())],
            "https://cdn1.epicgames.com/item/fn/tall"
        );
        fs::write(&path, "not base64").unwrap();
        assert!(super::covers(dir.path()).is_empty());
    }
}
