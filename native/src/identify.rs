use std::{fs::File, io::Read, os::windows::fs::FileExt, path::Path};

pub fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

pub fn read(file: &File, at: u64, len: usize) -> Option<Vec<u8>> {
    if len > 4 * 1024 * 1024 {
        return None;
    }
    let mut data = vec![0; len];
    (file.seek_read(&mut data, at).ok()? == len).then_some(data)
}

// GCZ stores block offsets and checksums before the data. Only the first
// 32 decoded bytes are needed for Dolphin's system and game ID.
pub fn gcz(path: &Path, head: &[u8]) -> Option<Vec<u8>> {
    let offset = |at: usize| Some(u64::from_le_bytes(head.get(at..at + 8)?.try_into().ok()?));
    let count = word(head, 28)? as u64;
    if count == 0 {
        return None;
    }
    let stored = 1u64 << 63;
    let first = offset(32)?;
    let start = first & !stored;
    let end = if count == 1 {
        offset(8)?
    } else {
        offset(40)? & !stored
    };
    let size = end.checked_sub(start)?;
    if size == 0 || size > word(head, 24)? as u64 + 64 {
        return None;
    }
    let file = File::open(path).ok()?;
    let at = 32 + count * 12 + start;
    if first & stored != 0 {
        return read(&file, at, 32);
    }
    let data = read(&file, at, size.min(65536) as usize)?;
    let mut header = vec![0; 32];
    flate2::read::ZlibDecoder::new(&data[..])
        .read_exact(&mut header)
        .ok()?;
    Some(header)
}

fn valid(id: &str, n: usize) -> bool {
    id.len() == n
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

pub fn n3ds(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    n3ds_product(|at| read(&file, at, 0x60))
}

pub fn n3ds_product(mut read_header: impl FnMut(u64) -> Option<Vec<u8>>) -> Option<String> {
    let head = read_header(0x100)?;
    let partition = if head.starts_with(b"NCSD") {
        read_header(word(&head, 32)? as u64 * 512 + 256)?
    } else {
        head
    };
    if !partition.starts_with(b"NCCH") {
        return None;
    }
    let product = std::str::from_utf8(partition.get(0x50..0x5a)?).ok()?;
    let id = product.get(6..)?;
    (matches!(product.get(..4), Some("CTR-" | "KTR-"))
        && product.as_bytes()[5] == b'-'
        && valid(id, 4))
    .then(|| id.into())
}

pub fn wii_u(path: &Path) -> Option<String> {
    let mut xml = String::new();
    File::open(path.parent()?.parent()?.join("meta/meta.xml"))
        .ok()?
        .take(1024 * 1024)
        .read_to_string(&mut xml)
        .ok()?;
    let doc = roxmltree::Document::parse(&xml).ok()?;
    let field = |key: &str| {
        doc.descendants()
            .find(|n| n.has_tag_name(key))?
            .text()
            .map(str::trim)
    };
    let product = field("product_code")?;
    let code = product.get(6..)?;
    let company = field("company_code")?;
    let maker = company.get(company.len().checked_sub(2)?..)?;
    (product.starts_with("WUP-")
        && product.as_bytes()[5] == b'-'
        && valid(code, 4)
        && valid(maker, 2))
    .then(|| format!("{code}{maker}"))
}

fn sfo(bytes: &[u8], field: &str) -> Option<String> {
    if !bytes.starts_with(b"\0PSF") {
        return None;
    }
    let keys = word(bytes, 8)? as usize;
    let values = word(bytes, 12)? as usize;
    for i in 0..(word(bytes, 16)? as usize).min(4096) {
        let entry = 20 + 16 * i;
        let key = keys + (word(bytes, entry)? & 65535) as usize;
        if bytes.get(key..key + field.len())? != field.as_bytes()
            || bytes.get(key + field.len())? != &0
        {
            continue;
        }
        let start = values + word(bytes, entry + 12)? as usize;
        let value = bytes.get(start..start + word(bytes, entry + 4)? as usize)?;
        let id = std::str::from_utf8(value).ok()?.trim_end_matches('\0');
        if valid(id, 9) && id[4..].bytes().all(|b| b.is_ascii_digit()) {
            return Some(id.into());
        }
    }
    None
}

pub fn ps3(path: &Path) -> Option<String> {
    let mut data = Vec::new();
    File::open(path.parent()?.parent()?.join("PARAM.SFO"))
        .ok()?
        .take(1024 * 1024)
        .read_to_end(&mut data)
        .ok()?;
    sfo(&data, "TITLE_ID")
}

pub fn pbp_part(path: &Path, index: usize) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let head = read(&file, 0, 40)?;
    if !head.starts_with(b"\0PBP") {
        return None;
    }
    let start = word(&head, 8 + index * 4)?;
    let end = word(&head, 12 + index * 4)?;
    read(&file, start as u64, end.checked_sub(start)? as usize)
}

pub fn pbp(path: &Path) -> Option<String> {
    let id = sfo(&pbp_part(path, 0)?, "DISC_ID")?;
    Some(format!("{}-{}", &id[..4], &id[4..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};
    use tempfile::tempdir;

    #[test]
    fn reads_the_first_block_of_a_compressed_gcz() {
        let dir = tempdir().unwrap();
        let mut disc = vec![0u8; 4096];
        disc[..6].copy_from_slice(b"GABC01");
        disc[28..32].copy_from_slice(&0xc2339f3du32.to_be_bytes());
        let mut encoder = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
        encoder.write_all(&disc).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut image = vec![0; 44];
        image[..4].copy_from_slice(&0xb10bc001u32.to_le_bytes());
        image[8..16].copy_from_slice(&(compressed.len() as u64).to_le_bytes());
        image[24..28].copy_from_slice(&4096u32.to_le_bytes());
        image[28] = 1;
        image.extend(compressed);
        let path = dir.path().join("image.gcz");
        fs::write(&path, &image).unwrap();
        assert_eq!(
            crate::art::dolphin_header(&path),
            (Some("gamecube"), Some("GABC01".into()))
        );
        fs::write(&path, &image[..44]).unwrap();
        assert_eq!(crate::art::dolphin_header(&path), (None, None));
    }

    #[test]
    fn recognizes_nintendo_metadata_and_rejects_bad_offsets() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.3ds");
        let mut rom = vec![0; 0x400];
        rom[0x100..0x104].copy_from_slice(b"NCSD");
        rom[0x120] = 1;
        rom[0x300..0x304].copy_from_slice(b"NCCH");
        rom[0x350..0x35a].copy_from_slice(b"CTR-P-TSTJ");
        fs::write(&path, &rom).unwrap();
        assert_eq!(n3ds(&path).as_deref(), Some("TSTJ"));
        rom[0x120] = 250;
        fs::write(&path, rom).unwrap();
        assert_eq!(n3ds(&path), None);
        fs::create_dir(dir.path().join("meta")).unwrap();
        fs::write(
            dir.path().join("meta/meta.xml"),
            "<menu><product_code>WUP-P-TEST</product_code><company_code>0001</company_code></menu>",
        )
        .unwrap();
        assert_eq!(
            wii_u(&dir.path().join("code/title.rpx")).as_deref(),
            Some("TEST01")
        );
    }

    #[test]
    fn pbp_serial_and_untrusted_metadata() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.pbp");
        let mut bytes = vec![0; 96];
        bytes[..4].copy_from_slice(b"\0PBP");
        bytes[8] = 40;
        bytes[12] = 96;
        let data = &mut bytes[40..];
        data[..4].copy_from_slice(b"\0PSF");
        data[8] = 36;
        data[12] = 45;
        data[16] = 1;
        data[24] = 10;
        data[36..43].copy_from_slice(b"DISC_ID");
        data[45..54].copy_from_slice(b"ULUS12345");
        fs::write(&path, &bytes).unwrap();
        assert_eq!(pbp(&path).as_deref(), Some("ULUS-12345"));
        bytes[12] = 1;
        fs::write(&path, bytes).unwrap();
        assert_eq!(pbp(&path), None);
    }
}
