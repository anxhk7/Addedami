use crate::library::Game;
use base64::{Engine, engine::general_purpose::STANDARD};
use eframe::egui::ColorImage;
use std::{
    fs::{self, File},
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

fn header(path: &Path, size: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(size)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

fn code(bytes: &[u8], offset: usize, len: usize) -> Option<String> {
    let id = bytes.get(offset..offset + len)?;
    id.iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        .then(|| String::from_utf8_lossy(id).into_owned())
}

pub fn dolphin_header(path: &Path) -> (Option<&'static str>, Option<String>) {
    let Some(head) = header(path, 65536) else {
        return (None, None);
    };
    let word = |at: usize| {
        head.get(at..at + 4)
            .map(|s| u32::from_be_bytes(s.try_into().unwrap()) as usize)
    };
    let offset = match head.get(..4) {
        Some(b"WBFS") => return (Some("wii"), code(&head, 0x200, 6)),
        Some(b"CISO") => 0x8000,
        Some(b"WIA\x01" | b"RVZ\x01") => 0x58,
        _ if word(0) == Some(0x20) && head.len() >= 32 => {
            let aligned = |i| word(i).unwrap().next_multiple_of(64);
            return (
                Some("wii"),
                code(&head, 64 + aligned(8) + aligned(16) + 0x190, 4),
            );
        }
        _ => 0,
    };
    let system = if word(offset + 0x18) == Some(0x5d1c9ea3) {
        "wii"
    } else if word(offset + 0x1c) == Some(0xc2339f3d) {
        "gamecube"
    } else {
        return (None, None);
    };
    (Some(system), code(&head, offset, 6))
}

fn cache_key(game: &Game) -> Option<String> {
    let path = &game.path;
    let system = game.system;
    let id = match system {
        "ps1" | "ps2" | "dreamcast" | "saturn" => crate::disc::serial(path, system)?,
        "gamecube" | "wii" | "dolphin" => {
            return game.disc_code.clone().or_else(|| dolphin_header(path).1);
        }
        "nds" => return Some(format!("ds-{}", code(&header(path, 16)?, 12, 4)?)),
        "gba" => code(&header(path, 176)?, 172, 4)?,
        "n64" => {
            let mut head = header(path, 64)?;
            let group = match head.get(..4)? {
                [0x80, 0x37, 0x12, 0x40] => 1,
                [0x37, 0x80, 0x40, 0x12] => 2,
                [0x40, 0x12, 0x37, 0x80] => 4,
                _ => return None,
            };
            for chunk in head.chunks_exact_mut(group) {
                chunk.reverse();
            }
            code(&head, 59, 4)?
        }
        "nes" | "snes" | "gb" | "gbc" | "genesis" | "atari2600" | "atari5200" | "atari7800"
        | "jaguar" => {
            if path.metadata().ok()?.len() > 16 * 1024 * 1024 {
                return None;
            }
            let rom = header(path, 16 * 1024 * 1024)?;
            let skip = if system == "snes" && rom.len() % 1024 == 512 {
                512
            } else {
                0
            };
            format!("{:08X}", crc32fast::hash(&rom[skip..]))
        }
        _ => return None,
    };
    Some(format!("{system}-{id}"))
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(320, 440).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        &img,
    ))
}

fn load(path: &Path) -> Option<ColorImage> {
    if fs::metadata(path).ok()?.len() > 12 * 1024 * 1024 {
        return None;
    }
    decode(&header(path, 12 * 1024 * 1024)?)
}

pub fn cover(game: &Game, cache: &Path) -> Option<ColorImage> {
    let beside = |ext: &str| game.path.with_extension(ext);
    let named = || -> Option<PathBuf> {
        let stem = game.path.file_stem()?.to_str()?.to_ascii_lowercase();
        let words = stem
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        Some(cache.join(format!("{}-~{words}.jpg", game.system)))
    };
    game.custom
        .iter()
        .find_map(|file| load(file))
        .or_else(|| {
            ["png", "jpg", "jpeg"]
                .iter()
                .find_map(|ext| load(&beside(ext)))
        })
        .or_else(|| load(&cache.join(format!("{}.jpg", cache_key(game)?))))
        .or_else(|| load(&named()?))
}

pub fn icon(game: &Game) -> Option<ColorImage> {
    let png = game.icon.strip_prefix("data:image/png;base64,")?;
    if png.len() > 512 * 1024 {
        return None;
    }
    decode(&STANDARD.decode(png).ok()?)
}
