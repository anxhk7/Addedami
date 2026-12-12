use super::*;
use std::os::windows::fs::MetadataExt;

pub(super) struct Root {
    pub path: PathBuf,
    pub top: Scope,
    pub nested: Scope,
}

type Candidate = (usize, &'static str);

#[derive(Default)]
pub(super) struct Scope {
    pub archives: bool,
    pub mixed: bool,
    pub formats: HashMap<&'static str, Vec<Candidate>>,
}

impl Scope {
    pub fn include(&mut self, index: usize, emu: &Emulator) {
        for &system in emu.systems {
            self.archives |= catalog::cartridge(system);
            for ext in catalog::formats(system) {
                let options = self.formats.entry(ext).or_default();
                if !options.contains(&(index, system)) {
                    options.push((index, system));
                }
            }
        }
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
    pub install: usize,
    pub system: &'static str,
    pub code: Option<String>,
}

impl Library {
    pub fn choices(&self, path: &Path) -> impl Iterator<Item = Candidate> {
        let list = self.playlists.get(&key(path));
        self.installs
            .iter()
            .enumerate()
            .flat_map(move |(index, install)| {
                install
                    .emu
                    .systems
                    .iter()
                    .copied()
                    .filter(move |id| {
                        catalog::accepts(id, path)
                            && list.is_none_or(|list| list.systems.contains(id))
                    })
                    .map(move |id| (index, id))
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
            let (install, system) = self
                .choices(path)
                .find(|&(index, system)| {
                    system == saved.system && self.installs[index].emu.id == saved.emulator
                })
                .ok_or_else(|| "The saved emulator is unavailable or incompatible.".to_string())?;
            return Ok(Selection {
                install,
                system,
                code: None,
            });
        }
        if let Some(list) = self.playlists.get(id) {
            let mut options = scope
                .candidates(path)
                .unwrap_or_default()
                .iter()
                .copied()
                .filter(|(_, system)| list.systems.contains(system));
            let scoped = options.next();
            let (install, system) = scoped
                .or_else(|| self.choices(path).next())
                .ok_or("No compatible emulator found for the discs in this playlist.")?;
            if ((scope.mixed || scoped.is_none()) && list.systems.len() > 1)
                || options.any(|(_, other)| other != system)
            {
                return Err("Choose one console and emulator for the entire playlist.".into());
            }
            return Ok(Selection {
                install,
                system,
                code: list.code.clone(),
            });
        }
        let options = scope
            .candidates(path)
            .ok_or("No compatible emulator found. Choose one in Emulators & folders.")?;
        let (install, system) = options[0];
        let ext = catalog::format(path).unwrap_or_default();
        let is = |s: &str| ext.eq_ignore_ascii_case(s);
        let shared = is("iso") || is("cue") || is("pbp");
        if (shared || is("gcz") || is("ciso") || is("rvz") || is("wia"))
            && let Some((detected, code)) = self.probe(path, id, meta, cache)
        {
            let (install, system) = options
                .iter()
                .copied()
                .find(|&(_, s)| s == detected)
                .or_else(|| self.choices(path).find(|&(_, s)| s == detected))
                .ok_or_else(|| {
                    format!(
                        "Detected {}. No compatible emulator is available.",
                        catalog::system_name(detected)
                    )
                })?;
            return Ok(Selection {
                install,
                system,
                code,
            });
        }
        if let Some(&(install, system)) = options.iter().find(|&&(_, s)| s == entry.system) {
            return Ok(Selection {
                install,
                system,
                code: None,
            });
        }
        if options.iter().any(|&(_, s)| s != system)
            || (scope.mixed && (shared || is("chd") || is("cso")))
        {
            return Err("The file format is shared by multiple consoles.".into());
        }
        Ok(Selection {
            install,
            system,
            code: None,
        })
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
