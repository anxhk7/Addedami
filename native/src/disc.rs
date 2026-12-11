use std::{fs::File, os::windows::fs::FileExt, path::Path};

// ISO 9660 and raw CDs store the same 2048 data bytes at different offsets.
// Only read the volume descriptor, bounded root directory and boot record.
pub fn serial(path: &Path, system: &str) -> Option<String> {
    let tracks = crate::library::tracks(path);
    let data = match tracks.as_ref() {
        Some(files) if path.extension()?.eq_ignore_ascii_case("gdi") => files.get(2)?.as_path(),
        Some(files) => files.first()?.as_path(),
        None => path,
    };
    let file = File::open(data).ok()?;
    let mut header = [0; 16];
    file.seek_read(&mut header, 0).ok()?;
    let raw = header.starts_with(b"\0\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\0");
    let sector = |index: u64| {
        let at = if raw {
            index * 2352 + if header[15] == 2 { 24 } else { 16 }
        } else {
            index * 2048
        };
        let mut bytes = [0u8; 2048];
        (file.seek_read(&mut bytes, at).ok()? == bytes.len()).then_some(bytes)
    };
    if matches!(system, "dreamcast" | "saturn") {
        let boot = sector(0)?;
        let offset = if boot.starts_with(b"SEGA SEGAKATANA") {
            64
        } else if boot.starts_with(b"SEGA SEGASATURN") {
            32
        } else {
            return None;
        };
        let id = std::str::from_utf8(&boot[offset..offset + 10]).ok()?.trim();
        return (id.len() >= 3
            && id
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b" -".contains(&b)))
        .then(|| id.to_owned());
    }
    let volume = sector(16)?;
    if &volume[1..6] != b"CD001" {
        return None;
    }
    let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap()) as u64;
    let start = word(&volume[158..162]);
    let count = word(&volume[166..170]).div_ceil(2048).min(8);
    for n in start..start + count {
        let records = sector(n)?;
        let mut remaining = records.as_slice();
        while let Some(&length) = remaining.first().filter(|&&n| n >= 34) {
            let record = remaining.get(..length as usize)?;
            let name = record.get(33..33 + record[32] as usize)?;
            if name
                .split(|b| *b == b';')
                .next()?
                .eq_ignore_ascii_case(b"SYSTEM.CNF")
            {
                let config = sector(word(&record[2..6]))?;
                return boot_serial(&String::from_utf8_lossy(&config));
            }
            remaining = &remaining[length as usize..];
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
