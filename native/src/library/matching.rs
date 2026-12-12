use super::*;
use std::os::windows::fs::MetadataExt;

pub(super) struct Root {
    pub path: PathBuf,
    pub top: Scope,
    pub nested: Scope,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub install: usize,
    pub system: &'static str,
    pub core: Option<usize>,
}

impl Install {
    fn formats(&self, install: usize) -> impl Iterator<Item = (&'static str, Candidate)> + '_ {
        let standalone = self.emu.systems.iter().flat_map(move |&system| {
            catalog::formats(system).map(move |ext| {
                (
                    ext,
                    Candidate {
                        install,
                        system,
                        core: None,
                    },
                )
            })
        });
        let cores = self.core_formats.iter().map(move |format| {
            (
                format.ext,
                Candidate {
                    install,
                    system: format.system,
                    core: Some(format.index),
                },
            )
        });
        standalone.chain(cores)
    }
}

#[derive(Default)]
pub(super) struct Scope {
    pub archives: bool,
    pub mixed: bool,
    pub retroarch: bool,
    pub formats: HashMap<&'static str, Vec<Candidate>>,
}

impl Scope {
    pub fn include(&mut self, index: usize, install: &Install) {
        self.retroarch |= install.emu.id == "retroarch";
        for (ext, candidate) in install.formats(index) {
            self.archives |= catalog::cartridge(candidate.system);
            let options = self.formats.entry(ext).or_default();
            if !options.contains(&candidate) {
                options.push(candidate);
            }
        }
    }

    pub fn saved_core(&self, path: &Path, cache: &ScanCache) -> bool {
        self.retroarch && !cache.core_matches.is_empty() && cache.core_matches.contains(&key(path))
    }

    pub fn candidates(&self, path: &Path) -> Option<&[Candidate]> {
        let ext = catalog::format(path)?;
        if ext.bytes().any(|byte| byte.is_ascii_uppercase()) {
            self.formats.get(ext.to_ascii_lowercase().as_str())
        } else {
            self.formats.get(ext)
        }
        .map(Vec::as_slice)
    }
}

pub(super) struct Selection {
    pub target: Candidate,
    pub code: Option<String>,
}

impl Library {
    fn plays_list(&self, candidate: Candidate, list: &sets::Playlist) -> bool {
        list.systems.contains(&candidate.system)
            && self.installs[candidate.install]
                .core(candidate.core)
                .is_none_or(|core| list.discs.iter().all(|p| core.accepts(candidate.system, p)))
    }

    pub fn choices(&self, path: &Path) -> impl Iterator<Item = Candidate> {
        let list = self.playlists.get(&key(path));
        let ext = catalog::format(path).unwrap_or_default();
        self.installs
            .iter()
            .enumerate()
            .flat_map(|(i, install)| install.formats(i))
            .filter_map(move |(format, target)| {
                (format.eq_ignore_ascii_case(ext)
                    && list.is_none_or(|l| self.plays_list(target, l)))
                .then_some(target)
            })
    }

    pub(super) fn select(
        &mut self,
        scope: &Scope,
        entry: &Entry,
        id: &str,
        meta: &fs::Metadata,
        cache: &mut ScanCache,
    ) -> Result<Selection, String> {
        let path = &entry.target;
        if let Some(saved) = cache.matches.get(id) {
            let target = self
                .choices(path)
                .find(|c| {
                    c.system == saved.system
                        && self.installs[c.install].match_id(c.core) == saved.emulator
                })
                .ok_or_else(|| match saved.emulator.strip_prefix("retroarch:") {
                    Some(core) => format!(
                        "Saved RetroArch core {core} is missing or incompatible. \
                         Choose another match or use automatic matching."
                    ),
                    None => "The saved emulator is unavailable or incompatible.".to_string(),
                })?;
            return Ok(Selection { target, code: None });
        }
        if let Some(list) = self.playlists.get(id) {
            let mut options = scope
                .candidates(path)
                .unwrap_or_default()
                .iter()
                .copied()
                .filter(|&candidate| self.plays_list(candidate, list));
            let scoped = options.next();
            let target = scoped
                .or_else(|| self.choices(path).next())
                .ok_or("No compatible emulator found for the discs in this playlist.")?;
            if ((scope.mixed || scoped.is_none()) && list.systems.len() > 1)
                || options.any(|other| other.system != target.system)
            {
                return Err("Choose one console and emulator for the entire playlist.".into());
            }
            return Ok(Selection {
                target,
                code: list.code.clone(),
            });
        }
        let options = scope
            .candidates(path)
            .ok_or("No compatible emulator found. Choose one in Emulators & folders.")?;
        let ext = catalog::format(path).unwrap_or_default();
        let is = |s: &str| ext.eq_ignore_ascii_case(s);
        let shared = is("iso") || is("cue") || is("pbp");
        if (shared || is("gcz") || is("ciso") || is("rvz") || is("wia"))
            && let Some((detected, code)) = self.probe(path, id, meta, cache)
        {
            let target = options
                .iter()
                .copied()
                .find(|c| c.system == detected)
                .or_else(|| self.choices(path).find(|c| c.system == detected))
                .ok_or_else(|| {
                    format!(
                        "Detected {}. No compatible emulator is available.",
                        catalog::system_name(detected)
                    )
                })?;
            return Ok(Selection { target, code });
        }
        if let Some(&target) = options.iter().find(|c| c.system == entry.system) {
            return Ok(Selection { target, code: None });
        }
        let target = options[0];
        if options.iter().any(|c| c.system != target.system)
            || (scope.mixed && (shared || is("chd") || is("cso")))
        {
            return Err("The file format is shared by multiple consoles.".into());
        }
        Ok(Selection { target, code: None })
    }

    fn probe(
        &mut self,
        path: &Path,
        id: &str,
        meta: &fs::Metadata,
        cache: &mut ScanCache,
    ) -> Option<(&'static str, Option<String>)> {
        // The sheet's timestamps say nothing about changes to its tracks.
        if path.extension()?.eq_ignore_ascii_case("cue") {
            return crate::disc::probe(path);
        }
        if let Some(d) = cache.discs.get(id)
            && d.size == meta.len()
            && d.created == meta.creation_time()
            && d.modified == meta.last_write_time()
            && let Some(system) = EMULATORS
                .iter()
                .flat_map(|emu| emu.systems.iter().copied())
                .find(|&s| s == d.system && catalog::accepts(s, path))
            && d.code.len() <= 16
            && d.code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" -".contains(&b))
        {
            self.reused_headers += 1;
            return Some((system, (!d.code.is_empty()).then(|| d.code.clone())));
        }
        let (system, code) = crate::disc::probe(path)?;
        cache.changed.push((
            id.into(),
            Disc {
                size: meta.len(),
                created: meta.creation_time(),
                modified: meta.last_write_time(),
                system: system.into(),
                code: code.clone().unwrap_or_default(),
            },
        ));
        Some((system, code))
    }
}
