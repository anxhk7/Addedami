use crate::{
    library::{Game, Runner},
    providers::Lookup,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use eframe::egui::ColorImage;
use std::{
    fs::{self, File},
    io::{Cursor, Read},
    path::Path,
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
    let Some(mut head) = header(path, 65536) else {
        return (None, None);
    };
    if head.starts_with(&0xb10bc001u32.to_le_bytes()) {
        head = crate::identify::gcz(path, &head).unwrap_or_default();
    }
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
    dolphin_disc(head.get(offset..).unwrap_or_default())
}

pub fn dolphin_disc(head: &[u8]) -> (Option<&'static str>, Option<String>) {
    if head.len() < 32 {
        return (None, None);
    }
    let system = if head[24..28] == [0x5d, 0x1c, 0x9e, 0xa3] {
        "wii"
    } else if head[28..32] == [0xc2, 0x33, 0x9f, 0x3d] {
        "gamecube"
    } else {
        return (None, None);
    };
    (Some(system), code(head, 0, 6))
}

// These are the same identifiers used for loose cartridges. Never inflate
// an entire archive member to find artwork, even with a bogus NCSD offset.
pub fn cartridge_id(system: &str, mut input: impl Read) -> Option<String> {
    if system == "n3ds" {
        let mut pos = 0;
        return crate::identify::n3ds_product(|at| {
            let skip = at.checked_sub(pos)?;
            if at > 1024 * 1024
                || std::io::copy(&mut input.by_ref().take(skip), &mut std::io::sink()).ok()? != skip
            {
                return None;
            }
            let mut buf = vec![0; 0x60];
            input.read_exact(&mut buf).ok()?;
            pos = at + 0x60;
            Some(buf)
        });
    }
    let mut bytes = [0; 176];
    let (len, offset) = match system {
        "nds" => (16, 12),
        "gba" => (176, 172),
        "n64" => (64, 59),
        _ => return None,
    };
    let head = &mut bytes[..len];
    input.read_exact(head).ok()?;
    if system == "n64" {
        let group = match head[..4] {
            [0x80, 0x37, 0x12, 0x40] => 1,
            [0x37, 0x80, 0x40, 0x12] => 2,
            [0x40, 0x12, 0x37, 0x80] => 4,
            _ => return None,
        };
        for chunk in head.chunks_exact_mut(group) {
            chunk.reverse();
        }
    }
    code(head, offset, 4)
}

fn cache_key(game: &Game) -> Option<String> {
    let path = game.first_disc();
    let system = game.system;
    if let Some(member) = &game.archive {
        if matches!(system, "n3ds" | "nds" | "gba" | "n64") {
            let prefix = match system {
                "n3ds" => "3ds",
                "nds" => "ds",
                other => other,
            };
            return Some(format!("{prefix}-{}", member.product.as_deref()?));
        }
        if system == "snes" && member.size % 1024 == 512 {
            return None;
        }
        return Some(format!("{system}-{:08X}", member.crc?));
    }
    let id = match system {
        "ps1" | "psp" if path.extension()?.eq_ignore_ascii_case("pbp") => {
            crate::identify::pbp(path)?
        }
        "ps1" | "ps2" | "dreamcast" | "saturn" => game
            .disc_code
            .clone()
            .or_else(|| crate::disc::serial(path, system))?,
        "gamecube" | "wii" | "dolphin" => {
            return game.disc_code.clone().or_else(|| dolphin_header(path).1);
        }
        "n3ds" => return Some(format!("3ds-{}", crate::identify::n3ds(path)?)),
        "wiiu" if path.extension()?.eq_ignore_ascii_case("rpx") => crate::identify::wii_u(path)?,
        "ps3" => crate::identify::ps3(path)?,
        "nds" => {
            return Some(format!(
                "ds-{}",
                cartridge_id(system, File::open(path).ok()?)?
            ));
        }
        "gba" | "n64" => cartridge_id(system, File::open(path).ok()?)?,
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

pub const MAX_COVER_SIZE: [u32; 2] = [540, 720];

fn thumbnail(
    bytes: &[u8],
    full: bool,
    max_size: [u32; 2],
    filter: image::imageops::FilterType,
) -> Option<image::DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    if !matches!(
        reader.format()?,
        image::ImageFormat::Png
            | image::ImageFormat::Jpeg
            | image::ImageFormat::WebP
            // The Riot Client keeps each game's icon as .ico.
            | image::ImageFormat::Ico
    ) {
        return None;
    }
    let mut img = reader.decode().ok()?;
    if full {
        let front = (img.height() * 7 + 5) / 10;
        if img.width() <= front || front == 0 {
            return None;
        }
        img = img.crop_imm(img.width() - front, 0, front, img.height());
    }
    // Keep enough resolution for crisp HiDPI (150%-200%) grid cards, horizontal
    // cartridge covers, and large Carousel center cases without upscaling blur.
    if img.width() > max_size[0] || img.height() > max_size[1] {
        img = img.resize(max_size[0], max_size[1], filter);
    }
    Some(img)
}

pub fn normalized(bytes: &[u8], full: bool) -> Option<Vec<u8>> {
    png(&thumbnail(
        bytes,
        full,
        MAX_COVER_SIZE,
        image::imageops::FilterType::CatmullRom,
    )?)
}

fn png(image: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    // Drop a redundant all-opaque alpha channel so saved PNGs stay compact and decode faster.
    let opaque_rgba = match image {
        image::DynamicImage::ImageRgba8(rgba) => rgba.pixels().all(|p| p[3] == u8::MAX),
        image::DynamicImage::ImageRgba16(rgba) => rgba.pixels().all(|p| p[3] == u16::MAX),
        _ => false,
    };
    if opaque_rgba {
        image
            .to_rgb8()
            .write_to(&mut out, image::ImageFormat::Png)
            .ok()?;
    } else {
        image.write_to(&mut out, image::ImageFormat::Png).ok()?;
    }
    Some(out.into_inner())
}

pub fn chosen_cover(path: &Path) -> Option<Vec<u8>> {
    normalized(&read_limited(path)?, false)
}

pub fn decode(bytes: &[u8]) -> Option<ColorImage> {
    decode_bounded(bytes, MAX_COVER_SIZE)
}

pub fn decode_bounded(bytes: &[u8], max_size: [u32; 2]) -> Option<ColorImage> {
    Some(color_image(thumbnail(
        bytes,
        false,
        max_size,
        image::imageops::FilterType::Triangle,
    )?))
}

fn color_image(image: image::DynamicImage) -> ColorImage {
    match image {
        image::DynamicImage::ImageRgb8(img) => {
            ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw())
        }
        other => {
            let img = other.into_rgba8();
            ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            )
        }
    }
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let len = fs::metadata(path).ok()?.len();
    if len > 12 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::with_capacity(len as usize);
    File::open(path)
        .ok()?
        .take(12 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

pub fn load(path: &Path) -> Option<ColorImage> {
    decode(&read_limited(path)?)
}

pub fn load_bounded(path: &Path, max_size: [u32; 2]) -> Option<ColorImage> {
    decode_bounded(&read_limited(path)?, max_size)
}

/// A store game's icon: an image the store cached, or the game's .exe.
pub fn store_icon(path: &Path) -> Option<ColorImage> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        crate::icons::executable(path)
    } else {
        load(path)
    }
}

pub fn lookup(game: &Game) -> Option<Lookup> {
    match (&game.runner, game.install()) {
        (_, Some(_)) => Some(Lookup {
            system: game.system,
            key: cache_key(game),
            name: crate::providers::words(
                &game.path.file_stem().unwrap_or_default().to_string_lossy(),
            ),
            url: None,
        }),
        // Only the art the store's catalog names. Steam games take theirs
        // from Steam's cache, in `custom`.
        (
            Runner::Store {
                cover: Some((key, url)),
                ..
            },
            _,
        ) => Some(Lookup {
            system: game.system,
            key: Some(key.clone()),
            name: String::new(),
            url: url.clone(),
        }),
        (Runner::Program(_), _) => match crate::ports::lookup(game) {
            Some(lookup) => Some(lookup),
            // Other games may be on Steam. Programs' names are never sent.
            None if game.system == "pc" => Some(Lookup {
                system: "steam",
                key: None,
                name: crate::steam::title(&game.name),
                url: None,
            }),
            None => None,
        },
        _ => None,
    }
}

pub fn local(
    game: &Game,
    legacy: &Path,
    native: Option<&Path>,
) -> (Option<ColorImage>, Option<Lookup>) {
    local_sized(game, legacy, native, MAX_COVER_SIZE)
}

pub fn local_sized(
    game: &Game,
    legacy: &Path,
    native: Option<&Path>,
    max_size: [u32; 2],
) -> (Option<ColorImage>, Option<Lookup>) {
    let selected = game
        .custom
        .iter()
        .find_map(|file| load_bounded(file, max_size))
        .or_else(|| {
            let beside = |path: &Path| {
                // A Microsoft Store game's path is its app ID, not a file.
                if !path.is_absolute() {
                    return None;
                }
                ["png", "jpg", "jpeg"]
                    .iter()
                    .find_map(|ext| load_bounded(&path.with_extension(ext), max_size))
            };
            if let Some(member) = &game.archive {
                return beside(&member.path);
            }
            beside(&game.path).or_else(|| {
                game.discs
                    .first()
                    .filter(|p| **p != game.path)
                    .and_then(|path| beside(path))
            })
        });
    if selected.is_some() {
        return (selected, None);
    }
    let Some(lookup) = lookup(game) else {
        return (None, None);
    };
    let cached = native.and_then(|root| lookup.file(root));
    if let Some(path) = &cached
        && let Some(image) = load_bounded(path, max_size)
    {
        let refresh = lookup.stale(path).then_some(lookup);
        return (Some(image), refresh);
    }
    // Only migrate downloaded art. A custom or adjacent file can be removed
    // intentionally and must never reappear as an automatic download.
    let legacy_thumbnail = |path: &Path| {
        thumbnail(
            &read_limited(path)?,
            false,
            MAX_COVER_SIZE,
            image::imageops::FilterType::CatmullRom,
        )
    };
    // The 0.3.0 app cached store art under other names.
    let legacy_image = lookup
        .key
        .as_ref()
        .filter(|_| lookup.url.is_none())
        .and_then(|id| legacy_thumbnail(&legacy.join(format!("{id}.jpg"))))
        .or_else(|| {
            if lookup.name.is_empty() {
                return None;
            }
            legacy_thumbnail(&legacy.join(format!("{}-~{}.jpg", lookup.system, lookup.name)))
        });
    if let Some(mut image) = legacy_image {
        if let Some(path) = cached
            && let Some(bytes) = png(&image)
        {
            let _ = crate::providers::save(&path, &bytes);
        }
        if image.width() > max_size[0] || image.height() > max_size[1] {
            image = image.resize(
                max_size[0],
                max_size[1],
                image::imageops::FilterType::Triangle,
            );
        }
        return (Some(color_image(image)), None);
    }
    // Without a cache name nothing is ever asked, so a retry would do nothing.
    let usable = lookup.file(Path::new("")).is_some();
    (None, usable.then_some(lookup))
}

pub fn icon(game: &Game, exe: &Path, saves: &mut crate::saves::Icons) -> Option<ColorImage> {
    if game.archive.is_some() {
        return None;
    }
    if let Some(icon) =
        crate::icons::game(game.first_disc(), game.system).or_else(|| saves.get(game, exe))
    {
        return Some(icon);
    }
    imported_icon(game)
}

pub fn imported_icon(game: &Game) -> Option<ColorImage> {
    let png = game.icon.strip_prefix("data:image/png;base64,")?;
    if png.len() > 512 * 1024 {
        return None;
    }
    decode(&STANDARD.decode(png).ok()?)
}

#[cfg(test)]
mod tests {
    // GOG Galaxy caches its covers and icons as WebP.
    #[test]
    fn webp_images_decode() {
        let image = image::RgbaImage::from_pixel(3, 2, image::Rgba([16, 36, 64, 255]));
        let mut bytes = vec![];
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(&image, 3, 2, image::ExtendedColorType::Rgba8)
            .unwrap();
        let decoded = super::decode(&bytes).unwrap();
        assert_eq!(decoded.size, [3, 2]);
        assert_eq!(
            decoded.pixels[0],
            eframe::egui::Color32::from_rgb(16, 36, 64)
        );
    }

    // The Riot Client keeps each game's icon as .ico.
    #[test]
    fn ico_icons_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("valorant.live.ico");
        let image = image::RgbaImage::from_pixel(16, 16, image::Rgba([246, 245, 240, 255]));
        image.save(&path).unwrap();
        assert_eq!(super::store_icon(&path).unwrap().size, [16, 16]);
    }
}
