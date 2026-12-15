//! Games the Microsoft Store or the Xbox app installed, from Windows' own
//! list of packages, and where the Store publishes their posters.
use serde_json::Value;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Component, Path, PathBuf},
};
use windows::{
    ApplicationModel::Package,
    Management::Deployment::{PackageManager, PackageTypes},
    Win32::System::SystemInformation::GetSystemWindowsDirectoryW,
    core::HSTRING,
};

/// The Store's public product catalog. No sign-in or key is needed.
pub const CATALOG: &str = "https://displaycatalog.mp.microsoft.com/v7.0/products/";
pub const IMAGES: &str = "https://store-images.s-microsoft.com/image/";

pub struct Game {
    pub name: String,
    /// `<package family>!<app>`, which Windows starts and updates keep. The
    /// package's folder is named after its version, so it can't key edits.
    pub app: String,
    pub icon: Option<PathBuf>,
    /// The product in the Store's catalog, which names the game's poster.
    pub store_id: Option<String>,
}

impl Game {
    /// The app as Explorer opens it. The ID is checked, so nothing else
    /// reaches the command line.
    pub fn link(&self) -> String {
        format!(r"shell:AppsFolder\{}", self.app)
    }
}

fn app_id(id: &str) -> bool {
    let part = |text: &str, most: usize| {
        (1..=most).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    };
    id.split_once('!').is_some_and(|(family, app)| {
        family
            .split_once('_')
            .is_some_and(|(name, publisher)| part(name, 128) && part(publisher, 13))
            && part(&app.replace('_', "-"), 64)
    })
}

/// The Store ID and logo that a game's `MicrosoftGame.config` names.
fn config(text: &str, folder: &Path) -> (Option<String>, Option<PathBuf>) {
    let Ok(xml) = roxmltree::Document::parse(text) else {
        return (None, None);
    };
    let element = |name: &str| xml.descendants().find(|node| node.has_tag_name(name));
    let store_id = element("StoreId")
        .and_then(|node| node.text())
        .map(str::trim)
        .filter(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(str::to_ascii_uppercase);
    let logo = element("ShellVisuals").and_then(|node| {
        ["Square150x150Logo", "StoreLogo", "Square44x44Logo"]
            .iter()
            .filter_map(|size| node.attribute(*size).map(Path::new))
            .filter(|logo| logo.components().all(|c| matches!(c, Component::Normal(_))))
            .map(|logo| folder.join(logo))
            .find(|logo| logo.is_file())
    });
    (store_id, logo)
}

/// Only games made with Microsoft's game tools have the config file, which
/// tells them from the Store's other apps.
fn games(package: &Package) -> windows::core::Result<Vec<Game>> {
    let folder = PathBuf::from(package.InstalledPath()?.to_os_string());
    let Some(text) = crate::steam::read(&folder.join("MicrosoftGame.config")) else {
        return Ok(vec![]);
    };
    let (store_id, icon) = config(&text, &folder);
    let mut games = vec![];
    // Add-ons have no entry on the Start menu, so none here.
    for entry in package.GetAppListEntries()? {
        let app = entry.AppUserModelId()?.to_string_lossy();
        let name = entry.DisplayInfo()?.DisplayName()?.to_string_lossy();
        if app_id(&app) && !name.trim().is_empty() {
            games.push(Game {
                name: name.trim().into(),
                app,
                icon: icon.clone(),
                store_id: store_id.clone(),
            });
        }
    }
    Ok(games)
}

/// Asked of Windows rather than %SystemRoot%, which whatever started Addedami
/// can change: these games play without a trust prompt.
fn explorer() -> Option<PathBuf> {
    let mut buffer = [0u16; 260];
    // SAFETY: Windows writes at most the buffer's length.
    let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut buffer)) } as usize;
    // Zero is an error; more than the buffer is the size it would need.
    let dir = buffer.get(..len).filter(|dir| !dir.is_empty())?;
    Some(PathBuf::from(OsString::from_wide(dir)).join("explorer.exe"))
}

/// Explorer, which starts the games, and the current user's games. One
/// unreadable package leaves out only itself.
pub fn installed() -> Option<(PathBuf, Vec<Game>)> {
    let explorer = explorer()?;
    let packages = PackageManager::new()
        .ok()?
        .FindPackagesByUserSecurityIdWithPackageTypes(&HSTRING::new(), PackageTypes::Main)
        .ok()?;
    let games = packages
        .into_iter()
        .flat_map(|package| games(&package).unwrap_or_default())
        .collect();
    Some((explorer, games))
}

pub fn product(store_id: &str) -> String {
    format!("{CATALOG}{store_id}?market=US&languages=en-US,neutral&fieldsTemplate=details")
}

/// The game's 2:3 poster, or its square box art, sized by the Store.
pub fn poster(product: &Value) -> Option<String> {
    let images = product["Product"]["LocalizedProperties"][0]["Images"].as_array()?;
    ["Poster", "BoxArt"].iter().find_map(|purpose| {
        images
            .iter()
            .filter(|image| image["ImagePurpose"] == *purpose)
            .find_map(|image| {
                let uri = image["Uri"].as_str()?;
                let id = uri
                    .strip_prefix("https:")
                    .unwrap_or(uri)
                    .strip_prefix(IMAGES.strip_prefix("https:")?)?;
                (!id.is_empty()
                    && !id.contains("..")
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)))
                .then(|| format!("{IMAGES}{id}?w=320"))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn app_ids_hold_only_a_package_family_and_app() {
        assert!(app_id("Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft"));
        assert!(app_id("Studio.Game_8wekyb3d8bbwe!Game_Shipping"));
        for bad in [
            "Studio_Game_8wekyb3d8bbwe!App",
            "Microsoft.4297127D64EC6_8wekyb3d8bbwe",
            "Microsoft.4297127D64EC6!Minecraft",
            "A_8wekyb3d8bbwe!App & calc",
            "A_8wekyb3d8bbwe!App\"",
            r"A_8wekyb3d8bbwe!..\App",
            "A_8wekyb3d8bbwe!",
            r"C:\Windows\notepad.exe",
        ] {
            assert!(!app_id(bad), "{bad}");
        }
    }

    #[test]
    fn explorer_is_found_through_windows() {
        assert!(explorer().unwrap().is_file());
    }

    #[test]
    fn the_config_names_the_store_id_and_a_logo_inside_the_package() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Content");
        std::fs::create_dir_all(folder.join("Assets")).unwrap();
        let logo = folder.join(r"Assets\Logo.png");
        for file in [&logo, &dir.path().join("outside.png")] {
            std::fs::write(file, "").unwrap();
        }
        let read = |id: &str, logo: &str| {
            let text = format!(
                r#"<?xml version="1.0"?><Game configVersion="1"><!-- <StoreId>9NTL0QDWZ4FS</StoreId> -->
                <ShellVisuals Square150x150Logo="{logo}"/><StoreId>{id}</StoreId></Game>"#
            );
            config(&text, &folder)
        };
        assert_eq!(
            read("9pgw18npbzv5", r"Assets\Logo.png"),
            (Some("9PGW18NPBZV5".into()), Some(logo))
        );
        assert_eq!(read("../9PGW18NPB", r"..\outside.png"), (None, None));
        assert_eq!(read("", "Missing.png"), (None, None));
        // Without a usable large logo, the next one named.
        let text =
            r#"<Game><ShellVisuals Square150x150Logo="Missing.png" StoreLogo="Store.png"/></Game>"#;
        std::fs::write(folder.join("Store.png"), "").unwrap();
        assert_eq!(config(text, &folder).1, Some(folder.join("Store.png")));
        assert_eq!(config("<Game>", &folder), (None, None));
    }

    #[test]
    fn posters_come_only_from_the_stores_image_host() {
        let of = |images: Value| {
            poster(&json!({"Product": {"LocalizedProperties": [{"Images": images}]}}))
        };
        let host = "//store-images.s-microsoft.com/image/";
        let boxart = json!({"ImagePurpose": "BoxArt", "Uri": format!("{host}apps.1.box")});
        assert_eq!(
            of(json!([
                boxart,
                {"ImagePurpose": "Poster", "Uri": format!("{host}apps.2.a-b")}
            ])),
            Some(format!("{IMAGES}apps.2.a-b?w=320"))
        );
        for bad in [
            "//example.com/image/apps.2",
            "http://store-images.s-microsoft.com/image/apps.2",
            "//store-images.s-microsoft.com/image/../x",
            "//store-images.s-microsoft.com/image/..",
            "//store-images.s-microsoft.com/image/a?b",
            host,
        ] {
            let poster = json!({"ImagePurpose": "Poster", "Uri": bad});
            assert_eq!(of(json!([poster])), None, "{bad}");
            // A bad poster falls back to the next one, then the box art.
            let next = json!({"ImagePurpose": "Poster", "Uri": format!("{host}apps.3")});
            assert_eq!(
                of(json!([poster, boxart, next])),
                Some(format!("{IMAGES}apps.3?w=320"))
            );
            assert_eq!(
                of(json!([poster, boxart])),
                Some(format!("{IMAGES}apps.1.box?w=320"))
            );
        }
        assert_eq!(poster(&json!({})), None);
    }
}
