use crate::{
    art,
    identify::{self, read, word},
};
use eframe::egui::ColorImage;
use std::{fs::File, io::Cursor, path::Path};

pub fn game(path: &Path, system: &str) -> Option<ColorImage> {
    match system {
        "nds" => {
            let file = File::open(path).ok()?;
            let at = word(&read(&file, 0x68, 4)?, 0)? as u64;
            if at == 0 {
                return None;
            }
            banner(&read(&file, at, 0x240)?)
        }
        "ps3" => art::load(&path.parent()?.parent()?.join("ICON0.PNG")),
        "ps1" | "psp" if path.extension()?.eq_ignore_ascii_case("pbp") => {
            art::decode(&identify::pbp_part(path, 1)?)
        }
        _ => None,
    }
}

fn banner(data: &[u8]) -> Option<ColorImage> {
    let mut pixels = [0u8; 4096];
    for i in 0..1024 {
        let index = (data[32 + i / 2] >> (4 * (i % 2))) as usize & 15;
        if index == 0 {
            continue;
        }
        let color = short(data, 0x220 + index * 2)?;
        let scale = |shift: u32| (((color >> shift) & 31) * 255 / 31) as u8;
        let x = (i / 64 % 4) * 8 + i % 8;
        let y = (i / 256) * 8 + i / 8 % 8;
        let pos = (32 * y + x) * 4;
        pixels[pos..pos + 4].copy_from_slice(&[scale(0), scale(5), scale(10), 255]);
    }
    pixels
        .iter()
        .any(|&p| p != 0)
        .then(|| ColorImage::from_rgba_unmultiplied([32, 32], &pixels))
}

fn short(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize)
}

// Read the first Windows icon group as data, without loading the executable.
pub fn executable(path: &Path) -> Option<ColorImage> {
    let file = File::open(path).ok()?;
    let dos = read(&file, 0, 64)?;
    if !dos.starts_with(b"MZ") {
        return None;
    }
    let pe = word(&dos, 60)? as u64;
    let head = read(&file, pe, 160)?;
    if !head.starts_with(b"PE\0\0") {
        return None;
    }
    let directory = match short(&head, 24)? {
        0x10b => 136,
        0x20b => 152,
        _ => return None,
    };
    let sections = read(
        &file,
        pe + 24 + short(&head, 20)? as u64,
        40 * short(&head, 6)?.min(96),
    )?;
    let offset = |rva: u32| {
        sections.as_chunks::<40>().0.iter().find_map(|s| {
            let rel = rva.checked_sub(word(s, 12)?)?;
            if rel >= word(s, 16)? {
                return None;
            }
            Some(word(s, 20)? as u64 + rel as u64)
        })
    };
    let base = offset(word(&head, directory)?)?;
    let child = |at: u64, wanted: Option<u32>, dir: bool| {
        let info = read(&file, base + at, 16)?;
        let count = short(&info, 12)? + short(&info, 14)?;
        let entries = read(&file, base + at + 16, 8 * count.min(4096))?;
        entries.as_chunks::<8>().0.iter().find_map(|e| {
            let target = word(e, 4)?;
            if wanted.is_some() && word(e, 0) != wanted || (target >> 31 != 0) != dir {
                return None;
            }
            Some((target & 0x7fffffff) as u64)
        })
    };
    let resource = |kind, id| {
        let table = child(0, Some(kind), true)?;
        let languages = child(table, id, true)?;
        let record = read(&file, base + child(languages, None, false)?, 8)?;
        read(
            &file,
            offset(word(&record, 0)?)?,
            word(&record, 4)? as usize,
        )
    };
    let group = resource(14, None)?;
    let best = group
        .get(6..)?
        .as_chunks::<14>()
        .0
        .iter()
        .take(short(&group, 4)?)
        .max_by_key(|item| (if item[0] == 0 { 256 } else { item[0] as usize }, item[6]))?;
    let data = resource(3, Some(short(best, 12)? as u32))?;
    if data.starts_with(b"\x89PNG") {
        return art::decode(&data);
    }
    // Older emulators store a DIB. Wrap it in a one-entry ICO directory.
    let mut ico = vec![0, 0, 1, 0, 1, 0];
    ico.extend_from_slice(&best[..8]);
    ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend(data);
    let mut reader = image::ImageReader::with_format(Cursor::new(ico), image::ImageFormat::Ico);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(256);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        &img,
    ))
}

#[test]
#[cfg(target_env = "msvc")]
fn windows_executable_embeds_the_preview_icon() {
    let icon = executable(&std::env::current_exe().unwrap()).unwrap();
    let expected =
        image::load_from_memory(include_bytes!("../../src/assets/icons/Addedami-DD.ico"))
            .unwrap()
            .into_rgba8();
    assert_eq!(
        icon,
        ColorImage::from_rgba_unmultiplied(
            [expected.width() as usize, expected.height() as usize],
            &expected
        )
    );
}

#[test]
fn ds_banner_has_transparent_background_and_tiled_pixels() {
    let mut bytes = [0u8; 0x240];
    assert!(banner(&bytes).is_none());
    bytes[0x20 + 32] = 0x10;
    bytes[0x222] = 31;
    let image = banner(&bytes).unwrap();
    assert_eq!(image.pixels[9], eframe::egui::Color32::RED);
    assert_eq!(image.pixels[0], eframe::egui::Color32::TRANSPARENT);
}
