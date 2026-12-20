use std::{
    cmp::Ordering,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const RELEASES_URL: &str = "https://api.github.com/repos/anxhk7/Addedami/releases?per_page=30";
const DOWNLOAD_PREFIX: &str = "https://github.com/anxhk7/Addedami/releases/download/";
const USER_AGENT: &str = "Addedami";
const RELEASES_LIMIT: u64 = 4 * 1024 * 1024;
const INSTALLER_LIMIT: u64 = 64 * 1024 * 1024;
const CHECKSUM_LIMIT: u64 = 1024;
const API_TIMEOUT: Duration = Duration::from_secs(15);
const INSTALLER_TIMEOUT: Duration = Duration::from_secs(120);
const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AddedamiNativePreview";
const TEMP_FOLDER: &str = "Addedami update";

pub enum Event {
    Downloading(String),
    Current,
    Failed(String),
    Ready { version: String, path: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: String,
    installer_name: String,
    installer_url: String,
    checksum_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pre {
    Num(u64),
    Text(String),
}

impl Ord for Pre {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Num(_)) => Ordering::Greater,
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Pre {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<Vec<Pre>>,
}

impl Version {
    fn parse(text: &str) -> Option<Self> {
        let (core, pre_str) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let mut parts = core.split('.');
        let major = parse_num(parts.next()?)?;
        let minor = parse_num(parts.next()?)?;
        let patch = parse_num(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre_str {
            Some(pre) => {
                if pre.is_empty() {
                    return None;
                }
                let mut idents = Vec::new();
                for part in pre.split('.') {
                    if part.is_empty()
                        || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    {
                        return None;
                    }
                    if part.bytes().all(|b| b.is_ascii_digit()) {
                        idents.push(Pre::Num(parse_num(part)?));
                    } else {
                        idents.push(Pre::Text(part.to_owned()));
                    }
                }
                Some(idents)
            }
            None => None,
        };
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_num(part: &str) -> Option<u64> {
    if part.is_empty()
        || (part.len() > 1 && part.starts_with('0'))
        || !part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    part.parse().ok()
}

fn newest(releases: &serde_json::Value, current: &str) -> Option<Release> {
    let current = Version::parse(current)?;
    let items = releases.as_array()?;
    let mut best: Option<(Version, Release)> = None;
    for item in items {
        if item.get("draft").and_then(serde_json::Value::as_bool) == Some(true) {
            continue;
        }
        let Some(tag) = item.get("tag_name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Some(version_str) = tag.strip_prefix('v') else {
            continue;
        };
        let Some(version) = Version::parse(version_str) else {
            continue;
        };
        if version <= current {
            continue;
        }
        let Some(assets) = item.get("assets").and_then(serde_json::Value::as_array) else {
            continue;
        };
        let installer_name = format!("Addedami-Native-Preview-{version_str}-x64-Setup.exe");
        let checksum_name = format!("{installer_name}.sha256");
        let mut installer_url = None;
        let mut checksum_url = None;
        for asset in assets {
            let Some(name) = asset.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(url) = asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            if !url.starts_with(DOWNLOAD_PREFIX) || url.bytes().any(|b| b <= 0x20 || b == 0x7f) {
                continue;
            }
            if name == installer_name {
                installer_url = Some(url.to_owned());
            } else if name == checksum_name {
                checksum_url = Some(url.to_owned());
            }
        }
        let (Some(installer_url), Some(checksum_url)) = (installer_url, checksum_url) else {
            continue;
        };
        if best.as_ref().is_none_or(|(best_v, _)| version > *best_v) {
            best = Some((
                version,
                Release {
                    version: version_str.to_owned(),
                    installer_name,
                    installer_url,
                    checksum_url,
                },
            ));
        }
    }
    best.map(|(_, release)| release)
}

fn allowed_redirect(url: &str) -> bool {
    if url.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    matches!(
        host.to_ascii_lowercase().as_str(),
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
    )
}

fn hex_lower(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn sha256(bytes: &[u8]) -> Result<String, String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut digest = [0u8; 32];
    // SAFETY: BCRYPT_SHA256_ALG_HANDLE is a predefined SHA-256 algorithm pseudo-handle;
    // `bytes` and `digest` are valid slices for this call, and `digest` is 32 bytes.
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut digest) };
    if status.is_err() {
        return Err("Could not verify the update download.".into());
    }
    Ok(hex_lower(&digest))
}

fn checksum_matches(checksum_file: &[u8], digest_hex: &str, installer_name: &str) -> bool {
    digest_hex.len() == 64
        && digest_hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && checksum_file == format!("{digest_hex}  {installer_name}\n").as_bytes()
}

fn matches_install_dir(location: Option<&str>, exe: &Path) -> bool {
    let Some(location) = location else {
        return false;
    };
    let Some(dir) = exe.parent().and_then(Path::to_str) else {
        return false;
    };
    let location = location.trim().trim_end_matches(['\\', '/']);
    let dir = dir.trim_end_matches(['\\', '/']);
    !location.is_empty() && location.to_lowercase() == dir.to_lowercase()
}

pub fn installed() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let location: Option<String> = hkcu
        .open_subkey(UNINSTALL_KEY)
        .ok()
        .and_then(|key| key.get_value("InstallLocation").ok());
    matches_install_dir(location.as_deref(), &exe)
}

fn client() -> Agent {
    Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(API_TIMEOUT))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn describe_http_error(err: ureq::Error) -> String {
    match err {
        ureq::Error::Timeout(_) => "The request timed out.".into(),
        ureq::Error::BodyExceedsLimit(_) => "The response was larger than expected.".into(),
        _ => "Could not reach GitHub.".into(),
    }
}

fn send_get(
    agent: &Agent,
    url: &str,
    timeout: Duration,
) -> Result<ureq::http::Response<ureq::Body>, String> {
    agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .config()
        .timeout_global(Some(timeout))
        .build()
        .call()
        .map_err(describe_http_error)
}

fn fetch_releases(agent: &Agent) -> Result<serde_json::Value, String> {
    let mut response = agent
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", USER_AGENT)
        .config()
        .timeout_global(Some(API_TIMEOUT))
        .build()
        .call()
        .map_err(describe_http_error)?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("GitHub returned HTTP {status}."));
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(RELEASES_LIMIT)
        .read_to_vec()
        .map_err(describe_http_error)?;
    serde_json::from_slice(&bytes)
        .map_err(|_| "Could not read release information from GitHub.".into())
}

fn download_asset(
    agent: &Agent,
    url: &str,
    limit: u64,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    if !url.starts_with(DOWNLOAD_PREFIX) {
        return Err("Unexpected update download address.".into());
    }
    let response = send_get(agent, url, timeout)?;
    let mut response = match response.status().as_u16() {
        301 | 302 | 307 | 308 => {
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or("Update server sent an incomplete redirect.")?;
            if !allowed_redirect(location) {
                return Err("Update download pointed to an unexpected host.".into());
            }
            send_get(agent, location, timeout)?
        }
        _ => response,
    };
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("GitHub returned HTTP {status}."));
    }
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(describe_http_error)
}

fn save_installer(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(TEMP_FOLDER);
    if let Err(err) = fs::remove_dir_all(&dir)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        return Err("Could not clear the temporary update folder.".into());
    }
    fs::create_dir_all(&dir)
        .map_err(|_| "Could not create the temporary update folder.".to_owned())?;
    let path = dir.join(name);
    fs::write(&path, bytes).map_err(|_| "Could not save the update installer.".to_owned())?;
    Ok(path)
}

pub fn check_and_download(current: &str, mut report: impl FnMut(Event)) {
    let agent = client();
    let releases = match fetch_releases(&agent) {
        Ok(releases) => releases,
        Err(reason) => {
            report(Event::Failed(reason));
            return;
        }
    };
    let Some(release) = newest(&releases, current) else {
        report(Event::Current);
        return;
    };
    report(Event::Downloading(release.version.clone()));
    let result = (|| -> Result<PathBuf, String> {
        let checksum_bytes =
            download_asset(&agent, &release.checksum_url, CHECKSUM_LIMIT, API_TIMEOUT)?;
        let installer_bytes = download_asset(
            &agent,
            &release.installer_url,
            INSTALLER_LIMIT,
            INSTALLER_TIMEOUT,
        )?;
        let digest = sha256(&installer_bytes)?;
        if !checksum_matches(&checksum_bytes, &digest, &release.installer_name) {
            return Err("The update download failed verification.".into());
        }
        save_installer(&release.installer_name, &installer_bytes)
    })();
    match result {
        Ok(path) => report(Event::Ready {
            version: release.version,
            path,
        }),
        Err(reason) => report(Event::Failed(reason)),
    }
}

pub fn install(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("The update installer is missing. Check for updates again.".into());
    }
    Command::new(path)
        .args(["/S", "/update"])
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not start the update installer. {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release_json(tag: &str, draft: bool) -> serde_json::Value {
        let ver = tag.strip_prefix('v').unwrap_or(tag);
        let exe = format!("Addedami-Native-Preview-{ver}-x64-Setup.exe");
        let sha = format!("{exe}.sha256");
        json!({
            "tag_name": tag,
            "draft": draft,
            "assets": [
                {
                    "name": exe,
                    "browser_download_url": format!("{DOWNLOAD_PREFIX}{tag}/{exe}")
                },
                {
                    "name": sha,
                    "browser_download_url": format!("{DOWNLOAD_PREFIX}{tag}/{sha}")
                }
            ]
        })
    }

    #[test]
    fn version_ordering_follows_semver_precedence() {
        let chain = [
            "0.4.0-1",
            "0.4.0-alpha",
            "0.4.0-alpha.1",
            "0.4.0-beta.2",
            "0.4.0-beta.10",
            "0.4.0-rc.1",
            "0.4.0",
            "0.4.1",
            "0.5.0-beta.1",
            "1.0.0",
        ];
        let parsed: Vec<_> = chain
            .iter()
            .map(|v| Version::parse(v).unwrap_or_else(|| panic!("should parse {v}")))
            .collect();
        for pair in parsed.windows(2) {
            assert!(pair[0] < pair[1], "{:?} should be < {:?}", pair[0], pair[1]);
        }
        assert_eq!(
            Version::parse("0.4.0-beta.2"),
            Version::parse("0.4.0-beta.2")
        );
    }

    #[test]
    fn malformed_versions_never_parse() {
        for bad in [
            "",
            "0.4",
            "0.4.0.1",
            "v0.4.0",
            "0.4.0-",
            "0.4.0-beta.",
            "0.4.0-.beta",
            "0.4.0-beta..1",
            "0.4.x",
            "01.4.0",
            "0.4.0-01",
            "0.4.0+build",
            "0.4.0-beta/1",
        ] {
            assert!(Version::parse(bad).is_none(), "expected None for {bad:?}");
        }
    }

    #[test]
    fn newest_filters_and_picks_highest_valid_release() {
        let electron = json!({
            "tag_name": "v0.3.0",
            "draft": false,
            "assets": [
                {
                    "name": "Addedami-0.3.0-Setup.exe",
                    "browser_download_url": format!("{DOWNLOAD_PREFIX}v0.3.0/Addedami-0.3.0-Setup.exe")
                }
            ]
        });
        let electron_newer = json!({
            "tag_name": "v9.0.0",
            "draft": false,
            "assets": [
                {
                    "name": "Addedami-9.0.0-Setup.exe",
                    "browser_download_url": format!("{DOWNLOAD_PREFIX}v9.0.0/Addedami-9.0.0-Setup.exe")
                }
            ]
        });
        let wrong_prefix = json!({
            "tag_name": "v0.9.0",
            "draft": false,
            "assets": [
                {
                    "name": "Addedami-Native-Preview-0.9.0-x64-Setup.exe",
                    "browser_download_url": "https://example.com/Addedami-Native-Preview-0.9.0-x64-Setup.exe"
                },
                {
                    "name": "Addedami-Native-Preview-0.9.0-x64-Setup.exe.sha256",
                    "browser_download_url": "https://example.com/Addedami-Native-Preview-0.9.0-x64-Setup.exe.sha256"
                }
            ]
        });
        let missing_sha = json!({
            "tag_name": "v0.9.1",
            "draft": false,
            "assets": [
                {
                    "name": "Addedami-Native-Preview-0.9.1-x64-Setup.exe",
                    "browser_download_url": format!("{DOWNLOAD_PREFIX}v0.9.1/Addedami-Native-Preview-0.9.1-x64-Setup.exe")
                }
            ]
        });
        let releases = json!([
            electron,
            electron_newer,
            wrong_prefix,
            missing_sha,
            release_json("v0.5.0", true),
            release_json("v0.4.0-beta.2", false),
            release_json("v0.4.0-beta.10", false),
            release_json("v0.4.0-beta.3", false),
            release_json("v0.4.0-rc.1", false),
            release_json("v0.4.0", false),
            release_json("v0.4.0-beta.1", false),
            release_json("0.8.0", false),
        ]);

        let picked = newest(&releases, "0.4.0-beta.2").unwrap();
        assert_eq!(picked.version, "0.4.0");
        assert_eq!(
            picked.installer_name,
            "Addedami-Native-Preview-0.4.0-x64-Setup.exe"
        );
        assert!(newest(&releases, "0.4.0").is_none());
        assert!(newest(&releases, "0.4.1").is_none());
        assert!(newest(&releases, "not-a-version").is_none());

        let only_betas = json!([
            release_json("v0.4.0-beta.2", false),
            release_json("v0.4.0-beta.10", false),
            release_json("v0.4.0-beta.3", false),
        ]);
        assert_eq!(
            newest(&only_betas, "0.4.0-beta.2").unwrap().version,
            "0.4.0-beta.10"
        );
    }

    #[test]
    fn checksum_line_requires_exact_lowercase_hash_name_and_newline() {
        let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let name = "Addedami-Native-Preview-0.4.0-x64-Setup.exe";
        let good = format!("{hash}  {name}\n");
        assert!(checksum_matches(good.as_bytes(), hash, name));

        let wrong_hash =
            format!("0000000000000000000000000000000000000000000000000000000000000000  {name}\n");
        assert!(!checksum_matches(wrong_hash.as_bytes(), hash, name));

        let wrong_name = format!("{hash}  Addedami-Native-Preview-0.4.1-x64-Setup.exe\n");
        assert!(!checksum_matches(wrong_name.as_bytes(), hash, name));

        let no_newline = format!("{hash}  {name}");
        assert!(!checksum_matches(no_newline.as_bytes(), hash, name));

        let crlf = format!("{hash}  {name}\r\n");
        assert!(!checksum_matches(crlf.as_bytes(), hash, name));

        let uppercase = format!("{}  {name}\n", hash.to_ascii_uppercase());
        assert!(!checksum_matches(uppercase.as_bytes(), hash, name));
        assert!(!checksum_matches(
            uppercase.as_bytes(),
            &hash.to_ascii_uppercase(),
            name
        ));
    }

    #[test]
    fn redirect_host_allows_only_github_asset_hosts_over_https() {
        assert!(allowed_redirect(
            "https://release-assets.githubusercontent.com/github-production-release-asset/1"
        ));
        assert!(allowed_redirect(
            "https://objects.githubusercontent.com/github-production-release-asset/2?sig=abc"
        ));
        assert!(allowed_redirect(
            "https://OBJECTS.GITHUBUSERCONTENT.COM/asset"
        ));

        for bad in [
            "http://release-assets.githubusercontent.com/asset",
            "http://objects.githubusercontent.com/asset",
            "https://release-assets.githubusercontent.com.example.com/asset",
            "https://objects.githubusercontent.com.example.com/asset",
            "https://evil-release-assets.githubusercontent.com/asset",
            "https://release-assets.githubusercontent.com@evil.com/asset",
            "https://user@release-assets.githubusercontent.com/asset",
            "https://objects.githubusercontent.com@evil.com/asset",
            "https://objects.githubusercontent.com:8443/asset",
            "https://objects.githubusercontent.com\\@evil.com/asset",
            "https://github.com/anxhk7/Addedami/releases",
            "",
        ] {
            assert!(!allowed_redirect(bad), "should reject {bad:?}");
        }
    }

    #[test]
    fn sha256_computes_known_digests() {
        assert_eq!(
            sha256(b"").unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn matches_install_dir_compares_folder_case_insensitively() {
        let exe = Path::new(
            r"C:\Users\Player\AppData\Local\Programs\Addedami Native Preview\addedami.exe",
        );
        assert!(matches_install_dir(
            Some(r"c:\users\player\appdata\local\programs\addedami native preview"),
            exe
        ));
        assert!(matches_install_dir(
            Some(r"C:\Users\Player\AppData\Local\Programs\Addedami Native Preview\"),
            exe
        ));
        assert!(!matches_install_dir(
            Some(r"C:\Users\Player\AppData\Local\Programs\Other"),
            exe
        ));
        assert!(!matches_install_dir(None, exe));
        assert!(!matches_install_dir(Some(""), exe));
    }
}
