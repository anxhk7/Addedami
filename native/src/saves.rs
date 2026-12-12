use crate::{
    art, config, disc,
    identify::read,
    library::{self, Game},
};
use eframe::egui::{Color32, ColorImage};
use std::{
    collections::HashMap,
    fs::{self, File},
    path::{Path, PathBuf},
};

// Owned by the local thumbnail worker. Index card directories once per scan,
// then read only the icon for each requested game.
#[derive(Default)]
pub struct Icons {
    cards: HashMap<&'static str, Index>,
}

#[derive(Default)]
struct Index {
    nand: Option<PathBuf>,
    entries: HashMap<String, Vec<Save>>,
}

struct Save {
    path: PathBuf,
    offset: u64,
    entry: Option<[u8; 64]>,
}

impl Icons {
    pub fn get(&mut self, game: &Game, exe: &Path) -> Option<ColorImage> {
        let system = game.system;
        let id = match system {
            "gamecube" | "wii" => game
                .disc_code
                .clone()
                .or_else(|| art::dolphin_header(game.first_disc()).1)?,
            "ps1" => game
                .disc_code
                .clone()
                .or_else(|| disc::serial(game.first_disc(), system))?
                .replace('-', ""),
            _ => return None,
        };
        let dir = exe.parent()?;
        let index = self
            .cards
            .entry(system)
            .or_insert_with(|| Index::new(system, dir).unwrap_or_default());
        if system == "wii" {
            let title = format!(
                "{:08x}",
                u32::from_be_bytes(id.as_bytes().get(..4)?.try_into().ok()?)
            );
            let root = index.nand.as_ref()?.join("title");
            return ["00010000", "00010001"].iter().find_map(|kind| {
                let file = File::open(root.join(kind).join(&title).join("data/banner.bin")).ok()?;
                if read(&file, 0, 4)? != b"WIBN" {
                    return None;
                }
                let data = read(&file, 0xa0 + 192 * 64 * 2, 48 * 48 * 2)?;
                texture(48, &data, None)
            });
        }
        index.entries.get(&id)?.iter().find_map(Save::icon)
    }
}

impl Index {
    fn new(system: &str, dir: &Path) -> Option<Self> {
        let ps = system == "ps1";
        let ini = config::settings(if ps { "duckstation" } else { "dolphin" }, dir)?;
        let root = if ps {
            ini.parent()?
        } else {
            ini.parent()?.parent()?
        };
        let text = ini
            .metadata()
            .ok()
            .filter(|m| m.len() <= 4 * 1024 * 1024)
            .and_then(|_| fs::read_to_string(&ini).ok())
            .unwrap_or_default();
        let setting = |section: &str, field: &str| {
            let mut active = false;
            for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
                if line.starts_with('[') {
                    active = line.trim_matches(['[', ']']).eq_ignore_ascii_case(section);
                } else if active
                    && let Some((key, value)) = line.split_once('=')
                    && key.trim().eq_ignore_ascii_case(field)
                    && !value.trim().is_empty()
                {
                    return Some(root.join(value.trim()));
                }
            }
            None
        };
        let mut index = Index::default();
        if system == "wii" {
            index.nand =
                Some(setting("General", "NANDRootPath").unwrap_or_else(|| root.join("Wii")));
            return Some(index);
        }
        let mut folders = if ps {
            vec![setting("MemoryCards", "Directory").unwrap_or_else(|| root.join("memcards"))]
        } else {
            let mut paths = vec![root.join("GC")];
            for slot in ["A", "B"] {
                paths.extend(setting("Core", &format!("GCIFolder{slot}Path")));
                if let Some(card) = setting("Core", &format!("Memcard{slot}Path"))
                    && let Some(parent) = card.parent()
                {
                    paths.push(parent.to_owned());
                }
            }
            paths
        };
        folders.sort();
        folders.dedup();
        let mut paths = vec![];
        for folder in folders {
            let _ = library::walk(&folder, if ps { 0 } else { 2 }, |item| {
                let path = item.path();
                let Some(ext) = path.extension() else { return };
                if (ps && ext.eq_ignore_ascii_case("mcd"))
                    || (!ps && (ext.eq_ignore_ascii_case("gci") || ext.eq_ignore_ascii_case("raw")))
                {
                    paths.push(path);
                }
            });
        }
        paths.sort();
        paths.dedup();
        let mut count = 0;
        for path in paths.into_iter().take(4096) {
            count += index.card(&path, ps).unwrap_or_default();
            if count >= 8192 {
                break;
            }
        }
        Some(index)
    }

    fn card(&mut self, path: &Path, ps: bool) -> Option<usize> {
        let mut count = 0;
        let file = File::open(path).ok()?;
        if ps {
            let directory = read(&file, 0, 2048)?;
            if !directory.starts_with(b"MC") {
                return None;
            }
            for (block, record) in directory.as_chunks::<128>().0.iter().enumerate().skip(1) {
                if record[0] != 0x51 {
                    continue;
                }
                let id: String = record[12..22]
                    .iter()
                    .filter(|b| b.is_ascii_alphanumeric())
                    .map(|&b| b as char)
                    .collect();
                count += 1;
                self.entries.entry(id).or_default().push(Save {
                    path: path.into(),
                    offset: block as u64 * 8192,
                    entry: None,
                });
            }
        } else {
            let gci = path.extension()?.eq_ignore_ascii_case("gci");
            let data = if gci {
                read(&file, 0, 64)?
            } else {
                read(&file, 8192, 16384)?
            };
            let directory = if gci {
                data.as_slice()
            } else {
                let (a, b) = data.split_at(8192);
                if b[0x1ffa..0x1ffc] > a[0x1ffa..0x1ffc] {
                    b
                } else {
                    a
                }
            };
            for entry in directory.as_chunks::<64>().0.iter().take(127) {
                if !entry[..6].iter().all(u8::is_ascii_alphanumeric) {
                    continue;
                }
                let id = String::from_utf8_lossy(&entry[..6]).into_owned();
                let block = be(entry, 0x36);
                if !gci && !(5..2048).contains(&block) {
                    continue;
                }
                count += 1;
                self.entries.entry(id).or_default().push(Save {
                    path: path.into(),
                    offset: if gci { 64 } else { block as u64 * 8192 },
                    entry: Some(*entry),
                });
            }
        }
        Some(count)
    }
}

fn be(data: &[u8], at: usize) -> usize {
    u16::from_be_bytes([data[at], data[at + 1]]) as usize
}

impl Save {
    fn icon(&self) -> Option<ColorImage> {
        let file = File::open(&self.path).ok()?;
        let Some(entry) = &self.entry else {
            return playstation(&read(&file, self.offset, 256)?);
        };
        let formats = be(entry, 0x30);
        let format = formats & 3;
        if format == 0 {
            return None;
        }
        let start = u32::from_be_bytes(entry[0x2c..0x30].try_into().ok()?) as u64
            + [0, 3584, 6144, 0][(entry[7] & 3) as usize];
        // CI8 either has its own palette or shares one after all eight frames.
        let palette = match format {
            1 => Some(
                (0..8)
                    .map(|i| [0, 1024, 2048, 1536][(formats >> (2 * i)) & 3])
                    .sum::<usize>(),
            ),
            3 => Some(1024),
            _ => None,
        };
        let size = palette.map_or(2048, |offset| offset + 512);
        // A raw card can be fragmented. Never cross a block into another save.
        let limit = if self.offset == 64 {
            be(entry, 0x38).min(2043) as u64 * 8192
        } else {
            8192
        };
        if start + size as u64 > limit {
            return None;
        }
        let data = read(&file, self.offset + start, size)?;
        texture(32, &data, palette)
    }
}

fn playstation(data: &[u8]) -> Option<ColorImage> {
    if !data.starts_with(b"SC") {
        return None;
    }
    let mut pixels = vec![Color32::TRANSPARENT; 256];
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let index = (data[128 + i / 2] >> (i % 2 * 4)) & 15;
        let at = 96 + index as usize * 2;
        let color = u16::from_le_bytes([data[at], data[at + 1]]) as usize;
        if color != 0 {
            *pixel = Color32::from_rgb(five(color), five(color >> 5), five(color >> 10));
        }
    }
    visible(16, pixels)
}

fn five(c: usize) -> u8 {
    ((c & 31) * 255 / 31) as u8
}

fn visible(side: usize, pixels: Vec<Color32>) -> Option<ColorImage> {
    pixels
        .iter()
        .any(|p| p.a() > 0)
        .then(|| ColorImage::new([side, side], pixels))
}

#[cfg(test)]
mod tests;

// Nintendo RGB5A3 textures use 4x4 direct-color or 8x4 indexed tiles.
fn texture(side: usize, data: &[u8], palette: Option<usize>) -> Option<ColorImage> {
    let width = if palette.is_some() { 8 } else { 4 };
    let mut pixels = vec![Color32::TRANSPARENT; side * side];
    for i in 0..pixels.len() {
        let at = palette.map_or(i * 2, |p| p + data[i] as usize * 2);
        let c = be(data, at);
        let x = i / (width * 4) % (side / width) * width + i % width;
        let y = i / (side * 4) * 4 + i / width % 4;
        pixels[y * side + x] = if c & 0x8000 != 0 {
            Color32::from_rgb(five(c >> 10), five(c >> 5), five(c))
        } else {
            let channel = |shift: usize| (((c >> shift) & 15) * 17) as u8;
            Color32::from_rgba_unmultiplied(
                channel(8),
                channel(4),
                channel(0),
                ((c >> 12) * 255 / 7) as u8,
            )
        };
    }
    visible(side, pixels)
}
