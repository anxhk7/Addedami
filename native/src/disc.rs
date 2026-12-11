use crate::identify::{read, word};
use std::{collections::HashSet, fs::File, os::windows::fs::FileExt, path::Path};

// Only shared formats need a probe. Opaque formats (CHD, CSO) need a
// folder association or a user choice.
pub fn probe(path: &Path) -> Option<(&'static str, Option<String>)> {
    let ext = path.extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("pbp") {
        let file = File::open(path).ok()?;
        let header = read(&file, 0, 40)?;
        let start = word(&header, 36)?;
        if !header.starts_with(b"\0PBP") || start < 40 {
            return None;
        }
        let data = read(&file, start as u64, 8)?;
        let system = match data.as_slice() {
            b"PSISOIMG" | b"PSTITLEI" => "ps1",
            _ => "psp",
        };
        return Some((system, None));
    }
    if !ext.eq_ignore_ascii_case("iso") && !ext.eq_ignore_ascii_case("cue") {
        let (system, code) = crate::art::dolphin_header(path);
        return Some((system?, code));
    }
    inspect(path)
}

pub fn serial(path: &Path, system: &str) -> Option<String> {
    let (detected, id) = inspect(path)?;
    (system == detected).then_some(id)?
}

// ISO 9660 and raw CDs store the same 2048 data bytes at different offsets.
// Only read the volume descriptor, bounded root directory and boot record.
fn inspect(path: &Path) -> Option<(&'static str, Option<String>)> {
    let tracks = crate::library::tracks(path);
    let data = match tracks.as_ref() {
        Some(files) if path.extension()?.eq_ignore_ascii_case("gdi") => files.get(2)?.as_path(),
        Some(files) => files.first()?.as_path(),
        None => path,
    };
    let file = File::open(data).ok()?;
    let mut header = [0; 64];
    let len = file.seek_read(&mut header, 0).ok()?;
    if len < 16 {
        return None;
    }
    let raw = header.starts_with(b"\0\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\0");
    let skip = if !raw {
        0
    } else if header[15] == 2 {
        24
    } else {
        16
    };
    let boot = header.get(skip..len)?;
    if !raw && let (Some(system), code) = crate::art::dolphin_disc(boot) {
        return Some((system, code));
    }
    for (magic, system, offset) in [
        (b"SEGA SEGAKATANA", "dreamcast", 64),
        (b"SEGA SEGASATURN", "saturn", 32),
    ] {
        if boot.starts_with(magic) {
            let id = read(&file, (offset + skip) as u64, 10)
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|s| s.trim().to_owned())
                .filter(|id| {
                    id.len() >= 3
                        && id.bytes().all(|b| {
                            b.is_ascii_uppercase() || b.is_ascii_digit() || b" -".contains(&b)
                        })
                });
            return Some((system, id));
        }
    }
    let sector = |index: u64| {
        let at = index * if raw { 2352 } else { 2048 } + skip as u64;
        let mut bytes = [0u8; 2048];
        (file.seek_read(&mut bytes, at).ok()? == bytes.len()).then_some(bytes)
    };
    let volume = sector(16)?;
    if &volume[1..6] == b"CD001" {
        let platform = String::from_utf8_lossy(&volume[8..40]);
        let platform = platform.trim_matches([' ', '\0']);
        if platform == "PSP GAME" {
            return Some(("psp", None));
        }
        let start = word(&volume, 158)? as u64;
        let count = word(&volume, 166)?.div_ceil(2048).min(8);
        let mut psx = false;
        for n in start..start + u64::from(count) {
            let records = sector(n)?;
            let mut remaining = records.as_slice();
            while let Some(&length) = remaining.first().filter(|&&n| n >= 34) {
                let record = remaining.get(..length as usize)?;
                let name = record
                    .get(33..33 + record[32] as usize)?
                    .split(|b| *b == b';')
                    .next()?;
                psx |= name.eq_ignore_ascii_case(b"PSX.EXE");
                if name.eq_ignore_ascii_case(b"SYSTEM.CNF") {
                    let config = sector(word(record, 2)? as u64)?;
                    let config = String::from_utf8_lossy(&config);
                    for line in config.lines() {
                        let Some((key, _)) = line.split_once('=') else {
                            continue;
                        };
                        let system = match key.trim().to_ascii_uppercase().as_str() {
                            "BOOT2" => "ps2",
                            "BOOT" => "ps1",
                            _ => continue,
                        };
                        return Some((system, boot_serial(line)));
                    }
                }
                remaining = &remaining[length as usize..];
            }
        }
        if psx && platform == "PLAYSTATION" {
            return Some(("ps1", None));
        }
    }
    Some((xbox(&file)?, None))
}

fn xbox(file: &File) -> Option<&'static str> {
    // Bare XDVDFS and the game partitions of full Xbox, XGD2 and XGD3 images.
    let size = file.metadata().ok()?.len();
    for base in [0, 0x18300000, 0xfd90000, 0x2080000] {
        let at = base + 32 * 2048;
        if at + 28 > size {
            continue;
        }
        let descriptor = read(file, at, 28)?;
        if !descriptor.starts_with(b"MICROSOFT*XBOX*MEDIA") {
            continue;
        }
        let start = base + u64::from(word(&descriptor, 20)?) * 2048;
        let root = read(file, start, word(&descriptor, 24)?.min(65536) as usize)?;
        let mut seen = HashSet::new();
        let mut todo = vec![0];
        while let Some(at) = todo.pop() {
            if !seen.insert(at) {
                continue;
            }
            let Some(entry) = root.get(at..).filter(|r| r.len() >= 14) else {
                continue;
            };
            if entry[12] & 0x10 == 0
                && let Some(name) = entry.get(14..14 + entry[13] as usize)
            {
                if name.eq_ignore_ascii_case(b"default.xex") {
                    return Some("xbox360");
                }
                if name.eq_ignore_ascii_case(b"default.xbe") {
                    return Some("xbox");
                }
            }
            for offset in [0, 2] {
                let link = u16::from_le_bytes([entry[offset], entry[offset + 1]]);
                if !matches!(link, 0 | 0xffff) {
                    todo.push(link as usize * 4);
                }
            }
        }
    }
    None
}

fn boot_serial(config: &str) -> Option<String> {
    for line in config.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !matches!(key.trim().to_ascii_uppercase().as_str(), "BOOT" | "BOOT2") {
            continue;
        }
        let file = value
            .rsplit(['\\', '/', ':'])
            .next()?
            .split([';', '\0'])
            .next()?
            .trim()
            .to_ascii_uppercase();
        let (label, number) = file.split_once(['_', '-'])?;
        let number = number.replace('.', "");
        if label.len() == 4
            && label.bytes().all(|b| b.is_ascii_uppercase())
            && number.len() == 5
            && number.bytes().all(|b| b.is_ascii_digit())
        {
            return Some(format!("{label}-{number}"));
        }
    }
    None
}

#[test]
fn boot_line_serial() {
    assert_eq!(
        boot_serial(r"BOOT2 = cdrom0:\SLUS_123.45;1").as_deref(),
        Some("SLUS-12345")
    );
    assert_eq!(boot_serial("BOOT = ../bad_path"), None);
}
