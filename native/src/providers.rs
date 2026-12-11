use crate::art;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

const RAW: &str = "https://raw.githubusercontent.com/";
const TDB: &str = "https://art.gametdb.com/";
const IMAGE_LIMIT: u64 = 8 * 1024 * 1024;
const DAT_LIMIT: u64 = 32 * 1024 * 1024;

pub struct Lookup {
    pub system: &'static str,
    pub key: Option<String>,
    pub name: String,
}

impl Lookup {
    pub fn file(&self, root: &Path) -> Option<PathBuf> {
        let id = match &self.key {
            Some(key)
                if key.len() <= 64
                    && key
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"- ".contains(&c)) =>
            {
                key.clone()
            }
            None if !self.name.is_empty()
                && self.name.len() <= 120
                && self
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b' ') =>
            {
                format!("{}-~{}", self.system, self.name)
            }
            _ => return None,
        };
        Some(root.join("covers").join(format!("{id}.png")))
    }

    fn serial(&self) -> Option<&str> {
        let key = self.key.as_deref()?;
        Some(key.split_once('-').map_or(key, |(_, serial)| serial))
    }

    fn direct(&self) -> Vec<(String, bool)> {
        let Some(id) = self.serial() else {
            return vec![];
        };
        if !id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
        {
            return vec![];
        }
        let platform = match self.system {
            "ps1" | "ps2" => {
                let set = if self.system == "ps1" { "psx" } else { "ps2" };
                return vec![(
                    format!("{RAW}xlenore/{set}-covers/main/covers/default/{id}.jpg"),
                    false,
                )];
            }
            "wii" | "gamecube" | "dolphin" => "wii",
            "nds" => "ds",
            "n3ds" => "3ds",
            "ps3" | "wiiu" => self.system,
            _ => return vec![],
        };
        let region = if platform == "ps3" {
            match id.as_bytes().get(2) {
                Some(b'U') => "US",
                Some(b'J') => "JA",
                _ => "EN",
            }
        } else {
            match id.as_bytes().get(3) {
                Some(b'E' | b'N') => "US",
                Some(b'J') => "JA",
                Some(b'K') => "KO",
                Some(b'W') => "ZH",
                Some(b'D') => "DE",
                Some(b'F') => "FR",
                Some(b'S') => "ES",
                Some(b'I') => "IT",
                Some(b'H') => "NL",
                Some(b'U') => "AU",
                _ => "EN",
            }
        };
        let wii = platform == "wii";
        let ext = if wii { "png" } else { "jpg" };
        let mut urls = vec![];
        for size in [if wii { "coverfullHQ" } else { "coverHQ" }, "cover"] {
            for country in [region, "US", "EN"] {
                let item = (
                    format!("{TDB}{platform}/{size}/{country}/{id}.{ext}"),
                    size == "coverfullHQ",
                );
                if !urls.contains(&item) {
                    urls.push(item);
                }
            }
        }
        urls
    }
}

pub fn words(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn encode(value: &str) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            result.push(b as char);
        } else {
            write!(result, "%{b:02X}").unwrap();
        }
    }
    result
}

// Catalog paths and thumbnail repository names mirror 0.3.0's libretro.ts.
fn catalog(system: &str) -> Option<(&'static str, &'static str)> {
    let (folder, name) = match system {
        "wiiu" => ("dat", "Nintendo - Wii U"),
        "nes" => ("no-intro", "Nintendo - Nintendo Entertainment System"),
        "snes" => ("no-intro", "Nintendo - Super Nintendo Entertainment System"),
        "gb" => ("no-intro", "Nintendo - Game Boy"),
        "gbc" => ("no-intro", "Nintendo - Game Boy Color"),
        "gba" => ("no-intro", "Nintendo - Game Boy Advance"),
        "genesis" => ("no-intro", "Sega - Mega Drive - Genesis"),
        "n64" => ("no-intro", "Nintendo - Nintendo 64"),
        "nds" => ("no-intro", "Nintendo - Nintendo DS"),
        "n3ds" => ("no-intro", "Nintendo - Nintendo 3DS"),
        "atari2600" => ("no-intro", "Atari - 2600"),
        "atari5200" => ("no-intro", "Atari - 5200"),
        "atari7800" => ("no-intro", "Atari - 7800"),
        "jaguar" => ("no-intro", "Atari - Jaguar"),
        "ps1" => ("redump", "Sony - PlayStation"),
        "ps2" => ("redump", "Sony - PlayStation 2"),
        "ps3" => ("redump", "Sony - PlayStation 3"),
        "psp" => ("redump", "Sony - PlayStation Portable"),
        "saturn" => ("redump", "Sega - Saturn"),
        "dreamcast" => ("redump", "Sega - Dreamcast"),
        "xbox" => ("redump", "Microsoft - Xbox"),
        "xbox360" => ("redump", "Microsoft - Xbox 360"),
        "gamecube" => ("redump", "Nintendo - GameCube"),
        "wii" => ("redump", "Nintendo - Wii"),
        _ => return None,
    };
    Some((
        match folder {
            "no-intro" => "metadat/no-intro",
            "redump" => "metadat/redump",
            _ => "dat",
        },
        name,
    ))
}

type Index = HashMap<String, Vec<String>>;
#[cfg(test)]
mod tests;
fn index(dat: &str) -> Index {
    let mut map = Index::new();
    for block in dat.split("\ngame (").skip(1) {
        let mut lines = block.lines().map(str::trim).take_while(|s| *s != ")");
        let Some(name) = lines.find_map(|l| l.strip_prefix("name \"")?.strip_suffix('"')) else {
            continue;
        };
        if name.is_empty() || name.len() > 240 {
            continue;
        }
        let mut add = |key: String| {
            if key.is_empty() {
                return;
            }
            let names = map.entry(key).or_default();
            if names.len() < 16 && !names.iter().any(|n| n == name) {
                names.push(name.into());
            }
        };
        add(words(name));
        let title = name.split(" (").next().unwrap();
        add(words(title));
        for article in [", The", ", An", ", A"] {
            if let Some((before, after)) = title.split_once(article)
                && (after.is_empty() || after.starts_with(' '))
            {
                add(words(&format!("{} {before}{after}", &article[2..])));
            }
        }
        for line in lines {
            if let Some(serial) = line
                .strip_prefix("serial \"")
                .and_then(|s| s.strip_suffix('"'))
            {
                add(serial.split('/').next().unwrap().replace([' ', '-'], ""));
            } else if let Some((_, rest)) = line.split_once(" crc ")
                && let Some(crc) = rest.split_whitespace().next()
                && crc.len() == 8
            {
                add(crc.to_ascii_uppercase());
            }
        }
    }
    map
}

fn titles<'a>(map: &'a Index, lookup: &Lookup) -> Vec<&'a str> {
    let serial = lookup.serial().unwrap_or_default().replace([' ', '-'], "");
    let mut names = map.get(&serial);
    if names.is_none()
        && matches!(lookup.system, "saturn" | "dreamcast")
        && let Some(short) = serial.strip_prefix("MK")
    {
        names = map.get(short);
    }
    let mut results: Vec<_> = names
        .or_else(|| map.get(&lookup.name))
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    results.sort_by_key(|n| {
        ["(USA", "(World", "(Europe"]
            .iter()
            .position(|s| n.contains(s))
            .unwrap_or(3)
    });
    results.truncate(3);
    results
}

fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}

type Fetch = Result<Option<Vec<u8>>, String>;
fn client() -> Agent {
    Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn fetch(client: &Agent, url: &str, limit: u64) -> Fetch {
    if !url.starts_with(TDB) && !url.starts_with(RAW) {
        return Err("Unsupported artwork host".into());
    }
    let mut response = client.get(url).call().map_err(|e| e.to_string())?;
    match response.status().as_u16() {
        200 => response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map(Some)
            .map_err(|e| e.to_string()),
        404 | 410 => Ok(None),
        status => Err(format!("Artwork request returned HTTP {status}")),
    }
}

pub struct Downloader {
    root: PathBuf,
    legacy: PathBuf,
    dat: Option<(&'static str, Index)>,
    missed: HashSet<PathBuf>,
    retry: Option<Instant>,
}

impl Downloader {
    pub fn new(root: PathBuf, legacy: PathBuf) -> Self {
        Self {
            root,
            legacy,
            dat: None,
            missed: HashSet::new(),
            retry: None,
        }
    }

    fn names(
        &mut self,
        lookup: &Lookup,
        folder: &str,
        name: &str,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Result<&Index, String> {
        if !matches!(&self.dat,Some((id,_)) if *id==lookup.system) {
            let file = format!("{}.dat", lookup.system);
            let local = self.root.join("dats").join(&file);
            let legacy = self.legacy.join("dats").join(file);
            let mut fallback = None;
            for path in [&local, &legacy] {
                if let Ok(meta) = path.metadata()
                    && meta.len() <= DAT_LIMIT
                    && let Ok(dat) = fs::read_to_string(path)
                    && dat.contains("\ngame (")
                {
                    let fresh = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age.as_secs() < 90 * 86400);
                    fallback = Some(dat);
                    if fresh {
                        self.dat = Some((lookup.system, index(fallback.as_ref().unwrap())));
                        return Ok(&self.dat.as_ref().unwrap().1);
                    }
                }
            }
            let url = format!(
                "{RAW}libretro/libretro-database/master/{folder}/{}.dat",
                encode(name)
            );
            let dat = match get(&url, DAT_LIMIT) {
                Ok(Some(body)) if body.windows(7).any(|w| w == b"\ngame (") => {
                    let text = String::from_utf8(body).map_err(|e| e.to_string())?;
                    save(&local, text.as_bytes()).map_err(|e| e.to_string())?;
                    text
                }
                result => fallback
                    .ok_or_else(|| result.err().unwrap_or_else(|| "Catalog unavailable".into()))?,
            };
            self.dat = Some((lookup.system, index(&dat)));
        }
        Ok(&self.dat.as_ref().unwrap().1)
    }

    fn find(&mut self, lookup: &Lookup, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        for (url, full) in lookup.direct() {
            if let Some(data) = get(&url, IMAGE_LIMIT)?
                && let Some(image) = art::normalized(&data, full)
            {
                return Ok(Some(image));
            }
        }
        let Some((folder, name)) = catalog(lookup.system) else {
            return Ok(None);
        };
        let map = self.names(lookup, folder, name, get)?;
        let base = format!(
            "{RAW}libretro-thumbnails/{}/master/Named_Boxarts/",
            name.replace(' ', "_")
        );
        for title in titles(map, lookup) {
            let clean = title.replace(
                ['&', '*', '/', ':', '\u{60}', '<', '>', '?', '\\', '|', '"'],
                "_",
            );
            let url = format!("{base}{}.png", encode(&clean));
            let Some(mut data) = get(&url, IMAGE_LIMIT)? else {
                continue;
            };
            // GitHub sometimes returns a symlink as the bare sibling filename.
            if data.len() <= 255
                && let Ok(link) = std::str::from_utf8(&data)
                && link.ends_with(".png")
                && !link.contains(['/', '\\', '\r', '\n'])
            {
                let Some(other) = get(&format!("{base}{}", encode(link)), IMAGE_LIMIT)? else {
                    continue;
                };
                data = other;
            }
            if let Some(image) = art::normalized(&data, false) {
                return Ok(Some(image));
            }
        }
        Ok(None)
    }

    fn download(&mut self, lookup: &Lookup, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        let Some(path) = lookup.file(&self.root) else {
            return Ok(None);
        };
        if let Some(image) = art::chosen_cover(&path) {
            return Ok(Some(image));
        }
        if self.missed.contains(&path) || self.retry.is_some_and(|t| Instant::now() < t) {
            return Ok(None);
        }
        match self.find(lookup, get) {
            Ok(Some(png)) => {
                save(&path, &png).map_err(|e| e.to_string())?;
                Ok(Some(png))
            }
            Ok(None) => {
                self.missed.insert(path);
                Ok(None)
            }
            Err(e) => {
                self.retry = Some(Instant::now() + Duration::from_secs(30));
                Err(e)
            }
        }
    }
}

pub fn worker(
    root: PathBuf,
    legacy: PathBuf,
    active: std::sync::Weak<()>,
) -> impl FnMut(&Lookup) -> Fetch {
    let client = client();
    let mut downloader = Downloader::new(root, legacy);
    move |lookup| {
        downloader.download(lookup, &|url, limit| {
            if active.upgrade().is_none() {
                return Err("Scan changed".into());
            }
            fetch(&client, url, limit)
        })
    }
}
