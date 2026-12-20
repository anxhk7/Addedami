use crate::{art, epic::CDN as EPIC, microsoft, riot, steam};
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
const JSON_LIMIT: u64 = 4 * 1024 * 1024;
/// Riot changes its library cards with each season, and the Store its posters.
const REFRESH_DAYS: u64 = 30;
const MAX_CANDIDATES: usize = 12;

#[derive(Clone)]
pub struct Lookup {
    pub system: &'static str,
    pub key: Option<String>,
    pub name: String,
    /// The one image a store's catalog names for the game.
    pub url: Option<String>,
}

impl Lookup {
    /// A cached cover this old is downloaded again, and kept while that fails.
    pub fn stale(&self, cached: &Path) -> bool {
        matches!(self.system, "riot" | "microsoft")
            && cached
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.elapsed().ok())
                .is_none_or(|age| age.as_secs() >= REFRESH_DAYS * 86400)
    }

    pub fn file(&self, root: &Path) -> Option<PathBuf> {
        let id = match &self.key {
            Some(key)
                if key.len() <= 64
                    && key
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_ ".contains(&c)) =>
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

pub(crate) fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}

#[derive(Debug)]
pub enum Failure {
    Timeout,
    Temporary(String),
    Permanent(String),
}

impl Failure {
    pub fn retryable(&self) -> bool {
        !matches!(self, Self::Permanent(_))
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Timeout => "Artwork request timed out.",
            Self::Temporary(s) | Self::Permanent(s) => s,
        })
    }
}

impl From<ureq::Error> for Failure {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::Timeout(_) => Self::Timeout,
            ureq::Error::BodyExceedsLimit(_) => {
                Self::Permanent("Artwork response too large.".into())
            }
            e => Self::Temporary(e.to_string()),
        }
    }
}

type Fetch = Result<Option<Vec<u8>>, Failure>;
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
    let allowed = [
        TDB,
        RAW,
        EPIC,
        microsoft::CATALOG,
        microsoft::IMAGES,
        steam::SEARCH,
        steam::COVERS,
    ]
    .iter()
    .any(|host| url.starts_with(host))
        || url == riot::CONFIG
        || riot::cdn(url);
    if !allowed {
        return Err(Failure::Permanent("Unsupported artwork host".into()));
    }
    // Give a slow GameTDB transfer more of the two-request budget for
    // the small front cover. Other providers retain the default timeout.
    let mut request = client.get(url);
    if url.starts_with(TDB) {
        let seconds = if url.contains("/cover/") { 20 } else { 10 };
        request = request
            .config()
            .timeout_global(Some(Duration::from_secs(seconds)))
            .build();
    }
    let mut response = request.call()?;
    match response.status().as_u16() {
        200 => response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map(Some)
            .map_err(Failure::from),
        404 | 410 => Ok(None),
        status => {
            let message = format!("Artwork request returned HTTP {status}.");
            Err(match status {
                408 | 429 | 500..=599 => Failure::Temporary(message),
                _ => Failure::Permanent(message),
            })
        }
    }
}

fn json(
    url: &str,
    get: &impl Fn(&str, u64) -> Fetch,
) -> Result<Option<serde_json::Value>, Failure> {
    Ok(get(url, JSON_LIMIT)?.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

pub struct Downloader {
    root: PathBuf,
    legacy: PathBuf,
    dat: Option<(&'static str, Index)>,
    missed: HashSet<PathBuf>,
    tdb_retry: Option<Instant>,
    github_retry: Option<Instant>,
    /// When each paused store can be asked again.
    store_retry: HashMap<&'static str, Instant>,
    /// Riot's public config, fetched once per scan.
    riot_config: Option<serde_json::Value>,
    standard_until: Option<Instant>,
}

impl Downloader {
    pub fn new(root: PathBuf, legacy: PathBuf) -> Self {
        Self {
            root,
            legacy,
            dat: None,
            missed: HashSet::new(),
            tdb_retry: None,
            github_retry: None,
            store_retry: HashMap::new(),
            riot_config: None,
            standard_until: None,
        }
    }

    fn names(
        &mut self,
        lookup: &Lookup,
        folder: &str,
        name: &str,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Result<&Index, Failure> {
        if !matches!(&self.dat, Some((id, _)) if *id == lookup.system) {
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
                    let parsed = index(&dat);
                    if parsed.is_empty() {
                        continue;
                    }
                    let fresh = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age.as_secs() < 90 * 86400);
                    if fresh {
                        self.dat = Some((lookup.system, parsed));
                        return Ok(&self.dat.as_ref().unwrap().1);
                    }
                    if fallback.is_none() {
                        fallback = Some(parsed);
                    }
                }
            }
            let url = format!(
                "{RAW}libretro/libretro-database/master/{folder}/{}.dat",
                encode(name)
            );
            let fresh = get(&url, DAT_LIMIT).and_then(|response| {
                let text = response
                    .and_then(|b| String::from_utf8(b).ok())
                    .ok_or_else(|| Failure::Permanent("Catalog unavailable.".into()))?;
                let parsed = index(&text);
                if parsed.is_empty() {
                    return Err(Failure::Permanent("Invalid artwork catalog.".into()));
                }
                // Read-only or full caches should not prevent an in-memory match.
                let _ = save(&local, text.as_bytes());
                Ok(parsed)
            });
            let parsed = match fresh {
                Ok(parsed) => parsed,
                Err(e) => fallback.ok_or(e)?,
            };
            self.dat = Some((lookup.system, parsed));
        }
        Ok(&self.dat.as_ref().unwrap().1)
    }

    fn direct_images(urls: &[(String, bool)], get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        for (url, full) in urls {
            if let Some(data) = get(url, IMAGE_LIMIT)?
                && let Some(image) = art::normalized(&data, *full)
            {
                return Ok(Some(image));
            }
        }
        Ok(None)
    }

    fn gametdb(&mut self, urls: &[(String, bool)], get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        let now = Instant::now();
        if self.tdb_retry.is_some_and(|until| now < until) {
            return Err(Failure::Temporary(
                "GameTDB is temporarily unavailable.".into(),
            ));
        }
        let (hq, standard) =
            urls.split_at(urls.partition_point(|(url, _)| !url.contains("/cover/")));
        // Prefer small front covers on a slow link. Still check the other
        // size on a miss, since the regional collections can differ.
        let result = if self.standard_until.is_some_and(|until| now < until) {
            match Self::direct_images(standard, get) {
                Ok(None) => Self::direct_images(hq, get),
                result => result,
            }
        } else {
            match Self::direct_images(hq, get) {
                Ok(None) => Self::direct_images(standard, get),
                Err(Failure::Timeout) => {
                    self.standard_until = Some(Instant::now() + Duration::from_secs(300));
                    match Self::direct_images(standard, get) {
                        Ok(None) => Err(Failure::Timeout),
                        result => result,
                    }
                }
                result => result,
            }
        };
        if result.as_ref().is_err_and(|e| e.retryable()) {
            self.tdb_retry = Some(Instant::now() + Duration::from_secs(30));
        }
        result
    }

    fn find(&mut self, lookup: &Lookup, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        if lookup.url.is_some() || matches!(lookup.system, "riot" | "microsoft" | "steam") {
            let system = lookup.system;
            if self
                .store_retry
                .get(system)
                .is_some_and(|until| Instant::now() < *until)
            {
                return Err(Failure::Temporary(format!(
                    "{} art is temporarily unavailable.",
                    crate::catalog::system_name(system)
                )));
            }
            let result = match &lookup.url {
                Some(url) => Self::direct_images(&[(url.clone(), false)], get),
                None if system == "riot" => self.riot(lookup, get),
                None if system == "steam" => Self::steam(lookup, get),
                None => Self::microsoft(lookup, get),
            };
            if result.as_ref().is_err_and(|e| e.retryable()) {
                self.store_retry
                    .insert(system, Instant::now() + Duration::from_secs(30));
            }
            return result;
        }
        let mut direct = lookup.direct();
        let mut failure = None;
        if direct.first().is_some_and(|(url, _)| url.starts_with(TDB)) {
            match self.gametdb(&direct, get) {
                Ok(Some(png)) => return Ok(Some(png)),
                Ok(None) => {}
                Err(err) => failure = Some(err),
            }
            direct.clear();
        }

        // An outage on one host must not pause the other host. Never remember
        // a failed primary request as a definite miss if the fallback has no match.
        if self
            .github_retry
            .is_some_and(|until| Instant::now() < until)
        {
            return Err(Failure::Temporary(
                "GitHub artwork is temporarily unavailable.".into(),
            ));
        }
        match self.github(lookup, &direct, get) {
            Ok(None) => failure.map_or(Ok(None), Err),
            Err(err) if err.retryable() => {
                self.github_retry = Some(Instant::now() + Duration::from_secs(30));
                Err(err)
            }
            result => result,
        }
    }

    fn libretro_base(name: &str) -> String {
        format!(
            "{RAW}libretro-thumbnails/{}/master/Named_Boxarts/",
            name.replace(' ', "_")
        )
    }

    fn push_unique(out: &mut Vec<Vec<u8>>, seen: &mut HashSet<u32>, image: Vec<u8>) {
        if out.len() >= MAX_CANDIDATES {
            return;
        }
        let hash = crc32fast::hash(&image);
        if seen.insert(hash) || !out.contains(&image) {
            out.push(image);
        }
    }

    fn collect_direct(
        urls: &[(String, bool)],
        get: &impl Fn(&str, u64) -> Fetch,
        out: &mut Vec<Vec<u8>>,
        seen: &mut HashSet<u32>,
        failure: &mut Option<Failure>,
    ) {
        for (url, full) in urls {
            if out.len() >= MAX_CANDIDATES {
                return;
            }
            match get(url, IMAGE_LIMIT) {
                Ok(Some(data)) => {
                    if let Some(image) = art::normalized(&data, *full) {
                        Self::push_unique(out, seen, image);
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    // An unreachable host would time out on each remaining URL too.
                    let stop = err.retryable();
                    failure.get_or_insert(err);
                    if stop {
                        return;
                    }
                }
            }
        }
    }

    /// The library card: the config names the game's theme manifest, which
    /// names the card.
    fn riot_card(
        &mut self,
        lookup: &Lookup,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Result<Option<String>, Failure> {
        let Some((product, patchline)) = lookup
            .key
            .as_deref()
            .and_then(|key| key.strip_prefix("riot-")?.rsplit_once('-'))
        else {
            return Ok(None);
        };
        if self.riot_config.is_none() {
            self.riot_config = json(riot::CONFIG, get)?;
        }
        let Some(config) = &self.riot_config else {
            return Ok(None);
        };
        let Some(theme) = riot::theme(config, product, patchline) else {
            return Ok(None);
        };
        Ok(json(&theme, get)?.and_then(|manifest| riot::card(&manifest, &theme)))
    }

    fn riot(&mut self, lookup: &Lookup, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        let Some(card) = self.riot_card(lookup, get)? else {
            return Ok(None);
        };
        Self::direct_images(&[(card, false)], get)
    }

    /// The Store's catalog names the game's poster.
    fn microsoft_poster(
        lookup: &Lookup,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Result<Option<String>, Failure> {
        let Some(id) = lookup.serial() else {
            return Ok(None);
        };
        Ok(json(&microsoft::product(id), get)?.and_then(|product| microsoft::poster(&product)))
    }

    fn microsoft(lookup: &Lookup, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        let Some(poster) = Self::microsoft_poster(lookup, get)? else {
            return Ok(None);
        };
        Self::direct_images(&[(poster, false)], get)
    }

    /// Steam's store search names the game's app.
    fn steam_urls(
        lookup: &Lookup,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Result<Vec<(String, bool)>, Failure> {
        let search = format!("{}{}", steam::SEARCH, encode(&lookup.name));
        let Some(results) = json(&search, get)? else {
            return Ok(vec![]);
        };
        Ok(steam::covers(&results, &lookup.name)
            .into_iter()
            .map(|url| (url, false))
            .collect())
    }

    fn steam(lookup: &Lookup, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        let covers = Self::steam_urls(lookup, get)?;
        Self::direct_images(&covers, get)
    }

    fn github_title(base: &str, title: &str, get: &impl Fn(&str, u64) -> Fetch) -> Fetch {
        let clean = title.replace(
            ['&', '*', '/', ':', '\u{60}', '<', '>', '?', '\\', '|', '"'],
            "_",
        );
        let url = format!("{base}{}.png", encode(&clean));
        let Some(mut data) = get(&url, IMAGE_LIMIT)? else {
            return Ok(None);
        };
        // GitHub sometimes returns a symlink as the bare sibling filename.
        if data.len() <= 255
            && let Ok(link) = std::str::from_utf8(&data)
            && link.ends_with(".png")
            && !link.contains(['/', '\\', '\r', '\n'])
        {
            let Some(other) = get(&format!("{base}{}", encode(link)), IMAGE_LIMIT)? else {
                return Ok(None);
            };
            data = other;
        }
        Ok(art::normalized(&data, false))
    }

    fn github(
        &mut self,
        lookup: &Lookup,
        direct: &[(String, bool)],
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Fetch {
        if let Some(image) = Self::direct_images(direct, get)? {
            return Ok(Some(image));
        }
        let Some((folder, name)) = catalog(lookup.system) else {
            return Ok(None);
        };
        let map = self.names(lookup, folder, name, get)?;
        let base = Self::libretro_base(name);
        for title in titles(map, lookup) {
            if let Some(image) = Self::github_title(&base, title, get)? {
                return Ok(Some(image));
            }
        }
        Ok(None)
    }

    fn find_all(
        &mut self,
        lookup: &Lookup,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Result<Vec<Vec<u8>>, Failure> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut failure = None;
        if lookup.url.is_some() || matches!(lookup.system, "riot" | "microsoft" | "steam") {
            let urls = match &lookup.url {
                Some(url) => Ok(vec![(url.clone(), false)]),
                None if lookup.system == "riot" => self
                    .riot_card(lookup, get)
                    .map(|url| url.into_iter().map(|u| (u, false)).collect()),
                None if lookup.system == "steam" => Self::steam_urls(lookup, get),
                None => Self::microsoft_poster(lookup, get)
                    .map(|url| url.into_iter().map(|u| (u, false)).collect()),
            };
            match urls {
                Ok(urls) => Self::collect_direct(&urls, get, &mut out, &mut seen, &mut failure),
                Err(err) => {
                    failure.get_or_insert(err);
                }
            }
        } else {
            let direct = lookup.direct();
            Self::collect_direct(&direct, get, &mut out, &mut seen, &mut failure);
            if out.len() < MAX_CANDIDATES
                && let Some((folder, name)) = catalog(lookup.system)
            {
                match self.names(lookup, folder, name, get) {
                    Ok(map) => {
                        let base = Self::libretro_base(name);
                        for title in titles(map, lookup) {
                            if out.len() >= MAX_CANDIDATES {
                                break;
                            }
                            match Self::github_title(&base, title, get) {
                                Ok(Some(image)) => Self::push_unique(&mut out, &mut seen, image),
                                Ok(None) => {}
                                Err(err) => {
                                    let stop = err.retryable();
                                    failure.get_or_insert(err);
                                    if stop {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Err(err) => {
                        failure.get_or_insert(err);
                    }
                }
            }
        }
        if out.is_empty()
            && let Some(err) = failure
        {
            return Err(err);
        }
        Ok(out)
    }

    fn download(
        &mut self,
        lookup: &Lookup,
        manual: bool,
        get: &impl Fn(&str, u64) -> Fetch,
    ) -> Fetch {
        let Some(path) = lookup.file(&self.root) else {
            return Ok(None);
        };
        if path.is_file() && lookup.stale(&path) {
            return match self.find(lookup, get) {
                Ok(Some(png)) => {
                    let _ = save(&path, &png);
                    Ok(Some(png))
                }
                // The old art stays while the store can't be reached.
                _ => Ok(art::chosen_cover(&path)),
            };
        }
        if let Some(image) = art::chosen_cover(&path) {
            return Ok(Some(image));
        }
        if manual {
            self.missed.remove(&path);
        } else if self.missed.contains(&path) {
            return Ok(None);
        }
        match self.find(lookup, get) {
            Ok(Some(png)) => {
                let _ = save(&path, &png);
                Ok(Some(png))
            }
            Ok(None) => {
                self.missed.insert(path);
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}

pub fn candidates(
    root: PathBuf,
    legacy: PathBuf,
    lookup: &Lookup,
) -> Result<Vec<Vec<u8>>, Failure> {
    let client = client();
    let mut downloader = Downloader::new(root, legacy);
    downloader.find_all(lookup, &|url, limit| fetch(&client, url, limit))
}

pub fn worker(
    root: PathBuf,
    legacy: PathBuf,
    active: std::sync::Weak<()>,
) -> impl FnMut(&Lookup, bool) -> Fetch {
    let client = client();
    let mut downloader = Downloader::new(root, legacy);
    move |lookup, manual| {
        downloader.download(lookup, manual, &|url, limit| {
            if active.upgrade().is_none() {
                return Err(Failure::Permanent("Scan changed".into()));
            }
            fetch(&client, url, limit)
        })
    }
}
