use super::*;
use std::{io::Read, os::windows::fs::MetadataExt, path::Component};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

const MAX_DISCS: usize = 32;
const MAX_BYTES: u64 = 64 * 1024;

pub(crate) struct Playlist {
    pub discs: Arc<[PathBuf]>,
    pub systems: Vec<&'static str>,
    pub code: Option<String>,
    tracks: Vec<PathBuf>,
}

fn check_path(path: &Path) -> Result<fs::Metadata, String> {
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("Cannot read {}. {e}", path.display()))?;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(format!("Linked paths are unsupported. {}", path.display()));
    }
    Ok(meta)
}

fn member(base: &Path, line: &str) -> Result<(PathBuf, fs::Metadata), String> {
    if line.trim() != line
        || line.contains([':', '"', '\u{feff}'])
        || line.chars().any(char::is_control)
    {
        return Err("Use relative disc filenames without quotes or URLs.".into());
    }
    if !disc_file(Path::new(line)) || line.ends_with(['/', '\\']) {
        return Err(format!("Expected a disc image or sheet. {line}"));
    }
    let mut path = base.to_owned();
    let mut meta = None;
    for part in Path::new(line).components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) if !name.to_string_lossy().ends_with(['.', ' ']) => {
                path.push(name);
                meta = Some(check_path(&path)?);
            }
            _ => return Err("Keep discs in the playlist folder or its subfolders.".into()),
        }
    }
    Ok((path, meta.ok_or("Missing disc filename.")?))
}

fn disc_file(path: &Path) -> bool {
    let Some(ext) = catalog::format(path) else {
        return false;
    };
    !["m3u", "wad", "rpx"]
        .iter()
        .any(|s| ext.eq_ignore_ascii_case(s))
        && catalog::DISC_SYSTEMS
            .iter()
            .any(|system| catalog::accepts(system, path))
}

impl Playlist {
    pub fn read(path: &Path) -> Result<Option<Self>, String> {
        let base = path.parent().ok_or("Missing playlist folder.")?;
        if !check_path(path)?.is_file() {
            return Err("Expected an M3U file.".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("Cannot read playlist. {e}"))?;
        let content = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        // Soundtracks can use other encodings. Check for a disc entry before
        // validating the whole list, even when the first line names audio.
        let looks_like_disc = String::from_utf8_lossy(content).lines().any(|line| {
            let line = line.trim();
            !line.starts_with('#') && disc_file(Path::new(line.trim_matches(['"', '\0'])))
        });
        if !looks_like_disc {
            return Ok(None);
        }
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Choose an M3U file up to 64 KiB.".into());
        }
        let text = std::str::from_utf8(content).map_err(|_| "Choose a UTF-8 playlist.")?;
        if text.contains('\0') {
            return Err("Invalid playlist contents.".into());
        }
        let mut discs = Vec::new();
        let mut systems = catalog::DISC_SYSTEMS.to_vec();
        let mut seen = HashSet::new();
        let mut code = None;
        let mut parts = Vec::new();
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if discs.len() == MAX_DISCS {
                return Err(format!("Playlists support up to {MAX_DISCS} discs."));
            }
            let (file, meta) = member(base, line)?;
            if !meta.is_file() || is_bios(&file, meta.len()) || !seen.insert(key(&file)) {
                return Err(format!("Invalid or repeated disc. {line}"));
            }
            if let Some(files) = tracks(&file) {
                if files.is_empty() {
                    return Err(format!("Invalid disc sheet. {line}"));
                }
                for track in files {
                    if !check_path(&track)?.is_file() {
                        return Err(format!("Invalid track. {}", track.display()));
                    }
                    parts.push(track);
                }
            }
            systems.retain(|system| catalog::accepts(system, &file));
            if let Some((detected, serial)) = crate::disc::probe(&file) {
                systems.retain(|&system| system == detected);
                if discs.is_empty() {
                    code = serial;
                }
            }
            if systems.is_empty() {
                return Err(format!(
                    "The discs do not share a compatible console. {line}"
                ));
            }
            discs.push(file);
        }
        if parts.iter().any(|track| seen.contains(&key(track))) {
            return Err("List the disc sheet only. Remove its individual tracks.".into());
        }
        Ok(Some(Self {
            discs: discs.into(),
            systems,
            code,
            tracks: parts,
        }))
    }
}

fn disc_label(tag: &str) -> Option<(usize, Option<usize>)> {
    let mut words = tag.split_whitespace();
    let kind = words.next()?;
    if !kind.eq_ignore_ascii_case("disc") && !kind.eq_ignore_ascii_case("disk") {
        return None;
    }
    let number = words.next()?.parse().ok()?;
    let total = match words.next() {
        None => None,
        Some(of) if of.eq_ignore_ascii_case("of") => Some(words.next()?.parse().ok()?),
        _ => return None,
    };
    (words.next().is_none() && (1..=MAX_DISCS).contains(&number)).then_some((number, total))
}

// Keep region, revision and other tags in the grouping key, even when they
// would normally be removed from the displayed title.
fn numbered(path: &Path) -> Option<(PathBuf, usize, Option<usize>)> {
    if !disc_file(path) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    // Walk back over contiguous trailing tags. A bare number must end
    // immediately before those tags or at the end of the filename stem.
    let mut label_end = stem.len();
    for (at, open) in stem.match_indices(['(', '[', ' ']).rev() {
        let tail = &stem[at + 1..];
        let (tag, rest) = match open {
            "(" | "[" => {
                let close = if open == "(" { ')' } else { ']' };
                let Some(parts) = tail.split_once(close) else {
                    continue;
                };
                if stem.len() - parts.1.len() == label_end {
                    label_end = stem[..at].trim_end().len();
                }
                parts
            }
            _ if at < label_end => (&stem[at + 1..label_end], &stem[label_end..]),
            _ => continue,
        };
        let Some((number, total)) = disc_label(tag) else {
            continue;
        };
        let base = stem[..at].trim_end().trim_end_matches('-').trim_end();
        if base.is_empty() {
            continue;
        }
        return Some((
            path.with_file_name(format!("{base}{rest}.{}", path.extension()?.to_str()?)),
            number,
            total,
        ));
    }
    None
}

impl Library {
    pub(super) fn group_discs(&mut self) {
        // Suppress members only after all sources have been scanned. A missing
        // or malformed playlist must never hide otherwise playable games.
        let mut members = HashSet::new();
        let mut reviewing = HashSet::new();
        let pending: HashSet<_> = self
            .pending
            .iter()
            .filter(|p| catalog::playlist(&p.path))
            .map(|p| key(&p.path))
            .collect();
        for (id, list) in &self.playlists {
            let target = if pending.contains(id) {
                &mut reviewing
            } else {
                &mut members
            };
            target.extend(list.discs.iter().chain(&list.tracks).map(|p| key(p)));
        }
        if !self.playlists.is_empty() {
            self.games.retain(|g| !members.contains(&key(&g.path)));
            self.pending.retain(|p| {
                let path = key(&p.path);
                !members.contains(&path) && !reviewing.contains(&path)
            });
        }
        let mut groups = HashMap::new();
        for (index, game) in self.games.iter().enumerate() {
            if !catalog::DISC_SYSTEMS.contains(&game.system) {
                continue;
            }
            if let Some((base, number, total)) = numbered(&game.path) {
                groups
                    .entry((game.install(), game.core, game.system, key(&base), total))
                    .or_insert_with(Vec::new)
                    .push((number, index, base));
            }
        }
        let mut grouped = HashSet::new();
        for ((_, _, _, _, total), mut set) in groups {
            if set.len() < 2 || total.is_some_and(|n| n != set.len()) {
                continue;
            }
            set.sort_unstable_by_key(|entry| entry.0);
            if set.iter().enumerate().any(|(i, entry)| entry.0 != i + 1) {
                continue;
            }
            let (_, first, base) = &set[0];
            let discs = set
                .iter()
                .map(|(_, i, _)| self.games[*i].path.clone())
                .collect();
            let game = &mut self.games[*first];
            game.discs = discs;
            if game.original == catalog::title(&game.path, "") {
                game.original = catalog::title(base, "");
                game.apply(game.edits.clone());
            }
            grouped.extend(set.iter().skip(1).map(|(_, i, _)| *i));
        }
        if !grouped.is_empty() {
            let mut index = 0;
            self.games.retain(|_| {
                index += 1;
                !grouped.contains(&(index - 1))
            });
        }
    }
}
