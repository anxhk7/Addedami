//! Games the Riot Client installed, from the files it keeps in
//! `%ProgramData%\Riot Games`, and where Riot publishes their library cards.
use crate::config::drive_path;
use serde_json::Value;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

/// The Riot Client's public config, which names each game's theme.
pub const CONFIG: &str =
    "https://clientconfig.rpg.riotgames.com/api/v1/config/public?namespace=keystone.products";

pub struct Game {
    pub name: String,
    /// The install folder, which keys the game's edits and cover.
    pub folder: PathBuf,
    /// The icon the client keeps beside the game's metadata.
    pub icon: Option<PathBuf>,
    /// `valorant`, `league_of_legends`: letters, digits and underscores.
    pub product: String,
    /// `live`, `pbe`.
    pub patchline: String,
}

impl Game {
    /// What RiotClientServices.exe needs to start the game. Both names are
    /// checked, so nothing else reaches the command line.
    pub fn arguments(&self) -> String {
        format!(
            "--launch-product={} --launch-patchline={}",
            self.product, self.patchline
        )
    }

    /// The cover cache key, which `providers` reads back.
    pub fn key(&self) -> String {
        format!("riot-{}-{}", self.product, self.patchline)
    }
}

/// `riot-<product>-<patchline>` must fit a cover cache key (64).
fn name_part(name: &str, most: usize) -> bool {
    (1..=most).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn local(path: &str) -> Option<PathBuf> {
    let path = PathBuf::from(path.replace('/', r"\"));
    (drive_path(&path) && !path.components().any(|c| c == Component::ParentDir)).then_some(path)
}

/// Riot's names for its games; the config has them too, but scans stay
/// offline.
fn title(product: &str, patchline: &str) -> String {
    let name = match product {
        "league_of_legends" => "League of Legends".into(),
        "valorant" => "VALORANT".into(),
        "teamfighttactics" => "Teamfight Tactics".into(),
        "bacon" => "Legends of Runeterra".into(),
        "lion" => "2XKO".into(),
        other => other.replace('_', " "),
    };
    match patchline {
        "live" => name,
        other => format!("{name} ({})", other.to_ascii_uppercase()),
    }
}

/// One `Metadata\<product>.<patchline>` folder, whose settings file names
/// where the game is installed.
fn game(metadata: &Path, folder: &str) -> Option<Game> {
    let (product, patchline) = folder.split_once('.')?;
    if !name_part(product, 40) || !name_part(patchline, 16) || product == "riot_client" {
        return None;
    }
    let dir = metadata.join(folder);
    let settings = crate::steam::read(&dir.join(format!("{folder}.product_settings.yaml")))?;
    let install = settings.lines().find_map(|line| {
        let value = line.strip_prefix("product_install_full_path:")?.trim();
        local(value.strip_prefix('"')?.strip_suffix('"')?)
    })?;
    let icon = dir.join(format!("{folder}.ico"));
    Some(Game {
        name: title(product, patchline),
        folder: install,
        icon: icon.is_file().then_some(icon),
        product: product.into(),
        patchline: patchline.into(),
    })
}

/// The Riot Client and the games it installed whose folders are still
/// there. No client, no games: nothing else can start them.
pub fn installed(data: &Path) -> Option<(PathBuf, Vec<Game>)> {
    let installs: Value =
        serde_json::from_str(&crate::steam::read(&data.join("RiotClientInstalls.json"))?).ok()?;
    let client = ["rc_default", "rc_live"]
        .iter()
        .filter_map(|key| local(installs.get(key)?.as_str()?))
        .find(|exe| {
            exe.file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("RiotClientServices.exe"))
                && exe.is_file()
        })?;
    let metadata = data.join("Metadata");
    let mut games: Vec<_> = fs::read_dir(&metadata)
        .ok()?
        .flatten()
        .take(256)
        .filter_map(|entry| game(&metadata, entry.file_name().to_str()?))
        .filter(|game| game.folder.is_dir())
        .collect();
    games.sort_by_key(Game::key);
    Some((client, games))
}

/// Riot's art comes only from its own CDN, over HTTPS.
pub fn cdn(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    host.strip_suffix(".secure.dyn.riotcdn.net")
        .is_some_and(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// A game's theme manifest, from the client's public config.
pub fn theme(config: &Value, product: &str, patchline: &str) -> Option<String> {
    let meta = &config[format!("keystone.products.{product}.patchlines.{patchline}")]["metadata"]["default"];
    let url = meta["theme_manifest"]
        .as_str()
        .or_else(|| meta["default_theme_manifest"].as_str())?;
    cdn(url).then(|| url.to_owned())
}

/// The library card, a 3:2 picture with the game's logo, which the manifest
/// names relative to itself.
pub fn card(manifest: &Value, manifest_url: &str) -> Option<String> {
    let library = &manifest["game_library"];
    let card = library["game_card_image"]
        .as_str()
        .or_else(|| library["product_card_image"].as_str())?;
    let url = if card.starts_with("https://") {
        card.to_owned()
    } else {
        let host = manifest_url.strip_prefix("https://")?.split('/').next()?;
        let origin = format!("https://{host}");
        let (mut base, mut rest) = (manifest_url.rsplit_once('/')?.0, card);
        while let Some(up) = rest.strip_prefix("../") {
            // Never above the manifest's own host.
            if base.len() <= origin.len() {
                return None;
            }
            base = base.rsplit_once('/')?.0;
            rest = up;
        }
        let rest = rest.strip_prefix("./").unwrap_or(rest);
        if rest.is_empty() || rest.contains("..") || rest.starts_with('/') {
            return None;
        }
        format!("{base}/{rest}")
    };
    cdn(&url).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn installed_games_need_the_client_a_settings_file_and_their_folder() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("Riot Games");
        let client = dir.path().join(r"Riot Client\RiotClientServices.exe");
        write(&client, "");
        let slashes = |path: &Path| path.display().to_string().replace('\\', "/");
        write(
            &data.join("RiotClientInstalls.json"),
            &json!({"rc_default": slashes(&client)}).to_string(),
        );
        let installed_at = |folder: &str, install: &Path| {
            let settings = format!(
                "patching_policy: \"manual\"\nproduct_install_full_path: \"{}\"\n",
                slashes(install)
            );
            write(
                &data.join(format!(r"Metadata\{folder}\{folder}.product_settings.yaml")),
                &settings,
            );
        };
        let valorant = dir.path().join(r"VALORANT\live");
        fs::create_dir_all(&valorant).unwrap();
        installed_at("valorant.live", &valorant);
        write(&data.join(r"Metadata\valorant.live\valorant.live.ico"), "");
        let pbe = dir.path().join("League PBE");
        fs::create_dir_all(&pbe).unwrap();
        installed_at("league_of_legends.pbe", &pbe);
        installed_at("riot_client.live", &valorant);
        installed_at("teamfighttactics.live", &dir.path().join("Gone"));
        installed_at("Bad.live", &valorant);
        // Too long for a cover cache key.
        installed_at(&format!("{}.live", "a".repeat(41)), &valorant);
        installed_at("league_of_legends.live.game_patch", &valorant);
        let (found, games) = installed(&data).unwrap();
        assert_eq!(found, client);
        let names: Vec<_> = games.iter().map(|g| (g.name.as_str(), g.key())).collect();
        assert_eq!(
            names,
            [
                (
                    "League of Legends (PBE)",
                    "riot-league_of_legends-pbe".into()
                ),
                ("VALORANT", "riot-valorant-live".into()),
            ]
        );
        assert_eq!(games[1].folder, valorant);
        assert!(games[1].icon.is_some() && games[0].icon.is_none());
        assert_eq!(
            games[1].arguments(),
            "--launch-product=valorant --launch-patchline=live"
        );
        fs::remove_file(&client).unwrap();
        assert!(installed(&data).is_none());
    }

    #[test]
    fn cards_come_from_the_config_and_manifest_on_riots_cdn_only() {
        let manifest = "https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/manifest.json";
        let config = json!({
            "keystone.products.valorant.patchlines.live": {
                "metadata": {"default": {"theme_manifest": manifest}}
            },
            "keystone.products.bad.patchlines.live": {
                "metadata": {"default": {"theme_manifest": "https://example.com/manifest.json"}}
            }
        });
        assert_eq!(
            theme(&config, "valorant", "live").as_deref(),
            Some(manifest)
        );
        assert_eq!(theme(&config, "bad", "live"), None);
        assert_eq!(theme(&config, "valorant", "pbe"), None);
        let card_of = |image: &str| {
            card(
                &json!({"game_library": {"game_card_image": image}}),
                manifest,
            )
        };
        assert_eq!(
            card_of("../game-card-image.png").as_deref(),
            Some(
                "https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/game-card-image.png"
            )
        );
        assert_eq!(
            card_of("card.png").as_deref(),
            Some(
                "https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/card.png"
            )
        );
        for bad in [
            "https://example.com/card.png",
            "../../../../../../b.secure.dyn.riotcdn.net/card.png",
            "../../../../../../../b.secure.dyn.riotcdn.net/card.png",
            "../../../../../../../card.png",
            "a/../../card.png",
            "/card.png",
        ] {
            assert_eq!(card_of(bad), None, "{bad}");
        }
        for host in [
            "https://valorant.secure.dyn.riotcdn.net.example.com/x",
            "https://user@valorant.secure.dyn.riotcdn.net/x",
            "http://valorant.secure.dyn.riotcdn.net/x",
            "https://.secure.dyn.riotcdn.net/x",
        ] {
            assert!(!cdn(host), "{host}");
        }
    }
}
