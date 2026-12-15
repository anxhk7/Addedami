//! GOG games, from the registry key GOG Galaxy and GOG's offline installers
//! write for each install, and the art Galaxy caches on disk.
use crate::{config::drive_path, library::Program, steam};
use std::{
    env, fs,
    path::{Component, Path, PathBuf},
};
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

const GAMES: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";

pub struct Game {
    pub id: u64,
    pub name: String,
    /// The install folder, which keys the game's edits and cover.
    pub folder: PathBuf,
    /// The game's own .exe: GOG games need no client to start.
    pub program: Program,
}

fn local(path: Option<String>) -> Option<PathBuf> {
    let path = PathBuf::from(path?.trim().trim_matches('"'));
    (drive_path(&path) && !path.components().any(|c| c == Component::ParentDir)).then_some(path)
}

/// One game's key, named by its product ID. DLC has its own key, which
/// names the game it depends on and starts the same .exe.
fn game(key: &str, value: impl Fn(&str) -> Option<String>) -> Option<Game> {
    let id = key.parse().ok().filter(|_| key.len() <= 20)?;
    if value("dependsOn").is_some_and(|base| !base.trim().is_empty()) {
        return None;
    }
    let name = value("gameName")?.trim().to_owned();
    let exe = local(value("exe")).filter(|exe| {
        exe.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    })?;
    let beside = exe.parent().map(Path::to_owned);
    if name.is_empty() {
        return None;
    }
    Some(Game {
        id,
        name,
        folder: local(value("path")).or_else(|| beside.clone())?,
        program: Program {
            arguments: value("launchParam").unwrap_or_default().trim().to_owned(),
            start_in: local(value("workingDir")).or(beside),
            target: exe,
        },
    })
}

/// The installed GOG games whose .exe is still there. A start folder that
/// is gone falls back to the .exe's, which always exists.
pub fn installed() -> Vec<Game> {
    let Ok(games) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(GAMES) else {
        return vec![];
    };
    games
        .enum_keys()
        .flatten()
        .take(10_000)
        .filter_map(|key| {
            let values = games.open_subkey(&key).ok()?;
            game(&key, |name| values.get_value(name).ok())
        })
        .filter(|game| game.program.target.is_file())
        .map(|mut game| {
            if !game.program.start_in.as_deref().is_some_and(Path::is_dir) {
                game.program.start_in = game.program.target.parent().map(Path::to_owned);
            }
            game
        })
        .collect()
}

/// The account folders of Galaxy's image cache in `%ProgramData%`.
pub fn accounts() -> Vec<PathBuf> {
    let Some(data) = env::var_os("ProgramData") else {
        return vec![];
    };
    fs::read_dir(PathBuf::from(data).join(r"GOG.com\Galaxy\webcache"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .take(64)
        .map(|entry| entry.path())
        .collect()
}

/// Galaxy's portrait covers for a game, newest first since old ones stay
/// behind when GOG changes its art, and its newest square icon.
pub fn art(accounts: &[PathBuf], id: u64) -> (Vec<PathBuf>, Option<PathBuf>) {
    let (mut covers, mut icons) = (vec![], vec![]);
    for account in accounts {
        let folder = account.join("gog").join(id.to_string());
        for entry in fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .take(256)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        {
            let path = entry.path();
            let ext = path.extension().map(|e| e.to_ascii_lowercase());
            if !ext.is_some_and(|e| e == "webp" || e == "png" || e == "jpg") {
                continue;
            }
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let stem = stem.to_ascii_lowercase();
            if stem.ends_with("_glx_vertical_cover") {
                covers.extend(steam::modified(path));
            } else if stem.ends_with("_glx_square_icon_v2") {
                icons.extend(steam::modified(path));
            }
        }
    }
    (
        steam::newest_first(covers).collect(),
        steam::newest_first(icons).next(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn key(values: &[(&str, &str)]) -> HashMap<String, String> {
        let mut key: HashMap<_, _> = [
            ("gameName", "Office Party Tech Demo"),
            ("path", r"C:\Games\Office Party"),
            ("exe", r"C:\Games\Office Party\OfficeParty.exe"),
            ("workingDir", r"C:\Games\Office Party"),
            ("launchParam", ""),
            ("dependsOn", ""),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        for (k, v) in values {
            key.insert((*k).into(), (*v).into());
        }
        key
    }

    fn read(id: &str, values: &[(&str, &str)]) -> Option<Game> {
        let key = key(values);
        game(id, |name| key.get(name).cloned())
    }

    #[test]
    fn keys_need_a_numeric_id_a_name_and_a_local_exe() {
        let game = read("1749944763", &[("launchParam", " -windowed ")]).unwrap();
        assert_eq!(
            (game.id, game.name.as_str()),
            (1749944763, "Office Party Tech Demo")
        );
        assert_eq!(game.folder, PathBuf::from(r"C:\Games\Office Party"));
        assert_eq!(game.program.arguments, "-windowed");
        assert_eq!(game.program.start_in, Some(r"C:\Games\Office Party".into()));
        // Folders fall back to the .exe's.
        let game = read("1", &[("path", ""), ("workingDir", r"..\x")]).unwrap();
        assert_eq!(game.folder, PathBuf::from(r"C:\Games\Office Party"));
        assert_eq!(game.program.start_in, Some(r"C:\Games\Office Party".into()));
        // Older installers quote their paths.
        let game = read(
            "1",
            &[("exe", r#""C:\Games\Office Party\OfficeParty.exe""#)],
        )
        .unwrap();
        assert_eq!(
            game.program.target,
            PathBuf::from(r"C:\Games\Office Party\OfficeParty.exe")
        );
        let game = read("1", &[("path", ""), ("workingDir", "")]).unwrap();
        assert_eq!(game.folder, PathBuf::from(r"C:\Games\Office Party"));
        assert_eq!(game.program.start_in, Some(r"C:\Games\Office Party".into()));
        for (id, values) in [
            ("12a", vec![]),
            ("1", vec![("dependsOn", "1749944763")]),
            ("1", vec![("gameName", " ")]),
            ("1", vec![("exe", r"\\server\share\game.exe")]),
            ("1", vec![("exe", r"C:\Games\..\Windows\game.exe")]),
            ("1", vec![("exe", r"C:\Games\game.bat")]),
        ] {
            assert!(read(id, &values).is_none(), "{id} {values:?}");
        }
    }

    #[test]
    fn art_is_the_newest_cover_and_icon_of_any_account() {
        let dir = tempfile::tempdir().unwrap();
        let file = |account: &str, name: &str| {
            let path = dir.path().join(account).join(r"gog\7").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "x").unwrap();
            path
        };
        let old = file("1", "a_glx_vertical_cover.webp");
        let old_icon = file("1", "a_glx_square_icon_v2.webp");
        file("1", "a_glx_bg_top_padding_7.webp");
        file("1", "c_glx_vertical_cover.txt");
        std::thread::sleep(std::time::Duration::from_millis(20));
        let new = file("2", "b_glx_vertical_cover.jpg");
        // A newer folder with an icon's name is not an icon.
        fs::create_dir(dir.path().join(r"2\gog\7\d_glx_square_icon_v2.png")).unwrap();
        let accounts = [dir.path().join("1"), dir.path().join("2")];
        assert_eq!(art(&accounts, 7), (vec![new, old], Some(old_icon)));
        assert_eq!(art(&accounts, 8), (vec![], None));
    }
}
