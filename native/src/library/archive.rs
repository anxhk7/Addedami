//! Archive entries have virtual library paths. Only the container and a
//! checked, single-file launch copy are ever opened as filesystem paths.
use super::{Emulator, catalog, key};
use serde::{Deserialize, Serialize};
use sevenz_rust2::{Archive, BlockDecoder, Password};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use zip::{CompressionMethod, ZipArchive};

const MAX_ENTRIES: usize = 4096;
const MAX_SIZE: u64 = 512 * 1024 * 1024;
const MEMORY_KIB: usize = 128 * 1024;
const TOO_LARGE: &str = "Archive exceeds 4,096 entries or 512 MiB compressed or unpacked.";
const CHANGED: &str = "The archive changed. Scan again before playing.";

mod cache;
mod session;
pub(super) use cache::Cache;
pub(super) use session::cleanup;
#[cfg(test)]
pub(super) use session::sweep;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    #[serde(skip)]
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub crc: Option<u32>,
    pub product: Option<String>,
    single: bool,
}

impl Member {
    pub fn identity(&self) -> PathBuf {
        self.path.join(self.name.replace('/', "\\"))
    }

    pub fn direct(&self, emulator: &Emulator) -> bool {
        self.single && (emulator.id == "mgba" || (emulator.id == "snes9x" && is_zip(&self.path)))
    }

    pub(super) fn open(&self) -> Result<Reader, String> {
        let reader = Reader::open(&self.path)?;
        // Artwork is optional and never authorizes a launch.
        let expected = Member {
            product: None,
            ..self.clone()
        };
        if !reader.members(&self.path)?.contains(&expected) {
            return Err(CHANGED.into());
        }
        Ok(reader)
    }
}

fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
}

fn safe_name(name: &str) -> bool {
    name.len() <= 1024
        && name.split(['/', '\\']).all(|part| {
            !part.is_empty()
                && part.encode_utf16().count() <= 255
                && !part.ends_with(['.', ' '])
                && !part.contains([':', '<', '>', '|', '"', '?', '*'])
                && !part.chars().any(char::is_control)
                && !catalog::windows_device(part)
        })
}

fn rom(path: &Path) -> bool {
    // Markdown documentation is common in arbitrary ZIPs.
    if catalog::format(path).is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        && path.file_stem().is_some_and(|s| {
            matches!(
                s.to_string_lossy().to_ascii_lowercase().as_str(),
                "readme" | "changelog" | "license" | "contributing" | "credits"
            )
        })
    {
        return false;
    }
    catalog::EMULATORS.iter().any(|e| {
        e.systems
            .iter()
            .any(|s| catalog::cartridge(s) && catalog::accepts(s, path))
    })
}

pub(super) enum Reader {
    Zip(ZipArchive<BufReader<File>>),
    Seven(Box<Archive>, BufReader<File>),
}

fn error(err: impl std::fmt::Display) -> String {
    format!("Could not read the archive. {err}")
}

pub(super) fn inspect(path: &Path) -> Result<Vec<Member>, String> {
    let mut reader = Reader::open(path)?;
    let mut members = reader.members(path)?;
    if let Reader::Zip(zip) = &mut reader {
        for member in &mut members {
            if let Some(system) = ["gba", "nds", "n64", "n3ds"]
                .into_iter()
                .find(|s| catalog::accepts(s, Path::new(&member.name)))
                && let Ok(file) = zip.by_name(&member.name)
            {
                member.product = crate::art::cartridge_id(system, file.take(member.size));
            }
        }
    }
    Ok(members)
}

impl Reader {
    fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(error)?;
        if file.metadata().map_err(error)?.len() > MAX_SIZE {
            return Err(TOO_LARGE.into());
        }
        let mut input = BufReader::new(file);
        if is_zip(path) {
            let zip = ZipArchive::new(input).map_err(error)?;
            if zip.has_duplicate_names() {
                return Err("Duplicate filenames in ZIP.".into());
            }
            Ok(Self::Zip(zip))
        } else {
            let archive =
                Archive::read_with_memory_limit(&mut input, &Password::empty(), MEMORY_KIB)
                    .map_err(error)?;
            Ok(Self::Seven(Box::new(archive), input))
        }
    }

    fn members(&self, path: &Path) -> Result<Vec<Member>, String> {
        let count = match self {
            Self::Zip(z) => z.len(),
            Self::Seven(a, _) => a.files.len(),
        };
        if count > MAX_ENTRIES {
            return Err(TOO_LARGE.into());
        }
        let mut remaining = MAX_SIZE;
        let mut seen = HashSet::new();
        let mut games = Vec::new();
        for i in 0..count {
            let (name, size, crc, directory, allowed) = match self {
                Self::Zip(z) => {
                    let f = z.by_index_data(i).map_err(error)?;
                    (
                        f.name().map_err(error)?.into_owned(),
                        f.size(),
                        Some(f.crc32()),
                        f.is_dir(),
                        f.is_file()
                            && !f.encrypted()
                            && matches!(
                                f.compression(),
                                CompressionMethod::Stored | CompressionMethod::Deflated
                            ),
                    )
                }
                Self::Seven(a, _) => {
                    let f = &a.files[i];
                    let attr = f.windows_attributes;
                    let link = f.has_windows_attributes
                        && (attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 || attr >> 28 == 0xa);
                    (
                        f.name.clone(),
                        f.size,
                        f.has_crc.then_some(f.crc as u32),
                        f.is_directory,
                        f.has_stream && !f.is_anti_item && !link && !a.is_file_encrypted(i),
                    )
                }
            };
            // Reaching one member of a solid 7z may decode preceding non-ROM entries.
            remaining = remaining.checked_sub(size).ok_or(TOO_LARGE)?;
            if directory || !rom(Path::new(&name)) {
                continue;
            }
            if !safe_name(&name) || !seen.insert(key(Path::new(&name))) {
                return Err("Unsafe or duplicate ROM filename.".into());
            }
            if !allowed || size == 0 {
                return Err("Empty, linked, encrypted or unsupported ROM entry.".into());
            }
            games.push(Member {
                path: path.to_owned(),
                single: count == 1 && !name.contains(['/', '\\']),
                name,
                product: None,
                size,
                crc,
            });
        }
        Ok(games)
    }

    pub(super) fn extract(
        &mut self,
        member: &Member,
        output: &mut File,
        memory_kib: usize,
    ) -> Result<(), String> {
        let mut copy = |input: &mut dyn Read| -> io::Result<()> {
            let mut data = input.take(member.size + 1);
            let mut buffer = [0; 32 * 1024];
            let mut hash = crc32fast::Hasher::new();
            loop {
                let n = data.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
                output.write_all(&buffer[..n])?;
            }
            if data.limit() != 1 || member.crc.is_some_and(|crc| crc != hash.finalize()) {
                return Err(io::Error::other("Incorrect ROM size or checksum."));
            }
            Ok(())
        };
        match self {
            Self::Zip(z) => copy(&mut z.by_name(&member.name).map_err(error)?).map_err(error),
            Self::Seven(a, input) => {
                // Solid blocks require draining earlier entries. Skip every
                // independent block, including unrelated encrypted data.
                let index = a
                    .files
                    .iter()
                    .position(|f| f.name == member.name)
                    .ok_or(CHANGED)?;
                let block = a.stream_map.file_block_index[index].ok_or(CHANGED)?;
                let mut found = false;
                BlockDecoder::new_with_memory_limit(
                    1,
                    memory_kib,
                    block,
                    a,
                    &Password::empty(),
                    input,
                )
                .for_each_entries(&mut |file, input| {
                    if !std::ptr::eq(file, &a.files[index]) {
                        return Ok(true);
                    }
                    copy(input)?;
                    found = true;
                    Ok(false)
                })
                .map_err(error)?;
                found.then_some(()).ok_or_else(|| CHANGED.into())
            }
        }
    }
}
