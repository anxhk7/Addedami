use super::*;
use tempfile::tempdir;

fn file(path: &Path, data: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

#[test]
fn reads_moved_duckstation_card_and_skips_deleted_saves() {
    let root = tempdir().unwrap();
    let dir = root.path();
    file(&dir.join("settings.ini"), "[MemoryCards]\nDirectory=other");
    let mut card = vec![0; 8192 + 256];
    card[..2].copy_from_slice(b"MC");
    card[128] = 0x51;
    card[140..150].copy_from_slice(b"SLUS-12345");
    card[256] = 0xa1;
    card[268..278].copy_from_slice(b"SLUS-99999");
    card[8192..8194].copy_from_slice(b"SC");
    card[8192 + 98] = 31;
    card[8192 + 128] = 0x10;
    let path = dir.join("other/Title.mcd");
    file(&path, &card);
    let index = Index::new("ps1", dir).unwrap();
    assert_eq!(index.entries.len(), 1);
    let save = &index.entries["SLUS12345"][0];
    let image = save.icon().unwrap();
    assert_eq!(image.pixels[0], Color32::TRANSPARENT);
    assert_eq!(image.pixels[1], Color32::RED);
    assert_eq!(fs::read(&path).unwrap(), card);
    fs::write(path, []).unwrap();
    assert!(save.icon().is_none());
}

#[test]
fn gci_uses_shared_palette_after_frames_and_rejects_bad_offset() {
    let root = tempdir().unwrap();
    let dir = root.path();
    file(&dir.join("portable.txt"), []);
    let mut save = vec![0; 64 + 8192];
    save[..6].copy_from_slice(b"GAME01");
    save[0x31] = 1 | (2 << 2);
    save[0x39] = 1;
    save[64 + 32] = 1;
    save[64 + 3072 + 2..64 + 3072 + 4].copy_from_slice(&0x83e0u16.to_be_bytes());
    let path = dir.join("User/GC/USA/Card A/save.gci");
    file(&path, &save);
    let index = Index::new("gamecube", dir).unwrap();
    let icon = index.entries["GAME01"][0].icon().unwrap();
    assert_eq!(icon.pixels[8], Color32::GREEN);
    save[0x2c..0x30].fill(255);
    file(&path, &save);
    let index = Index::new("gamecube", dir).unwrap();
    assert!(index.entries["GAME01"][0].icon().is_none());
}

#[test]
fn raw_card_uses_newer_directory_and_stays_inside_first_block() {
    let dir = tempdir().unwrap();
    let mut card = vec![0; 8192 * 6];
    let entry = &mut card[2 * 8192..];
    entry[0x1ffb] = 3;
    entry[..6].copy_from_slice(b"GAME02");
    entry[0x37] = 5;
    entry[0x31] = 2;
    entry[0x39] = 1;
    entry[3 * 8192..3 * 8192 + 2].copy_from_slice(&0x801fu16.to_be_bytes());
    let path = dir.path().join("MemoryCardA.raw");
    file(&path, &card);
    let mut index = Index::default();
    index.card(&path, false).unwrap();
    let mut save = index.entries.remove("GAME02").unwrap().pop().unwrap();
    assert_eq!(save.icon().unwrap().pixels[0], Color32::BLUE);
    save.entry.as_mut().unwrap()[0x2e] = 0x20;
    assert!(save.icon().is_none());
}

#[test]
fn wii_banner_respects_custom_nand_and_tile_order() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    file(&root.join("portable.txt"), []);
    let exe = root.join("Dolphin.exe");
    file(&exe, []);
    file(
        &root.join("User/Config/Dolphin.ini"),
        "[General]\nNANDRootPath=Custom",
    );
    let mut disc = [0; 32];
    disc[..6].copy_from_slice(b"TEST01");
    disc[24..28].copy_from_slice(&0x5d1c9ea3u32.to_be_bytes());
    file(&root.join("roms/Test.iso"), disc);
    let mut banner = vec![0; 0x60a0 + 48 * 48 * 2];
    banner[..4].copy_from_slice(b"WIBN");
    banner[0x60a0 + 32..0x60a0 + 34].copy_from_slice(&0xfc00u16.to_be_bytes());
    let path = root.join("User/Custom/title/00010000/54455354/data/banner.bin");
    file(&path, &banner);
    let lib = library::collect(root, None, vec![exe.clone()], vec![]);
    let mut icons = Icons::default();
    let icon = icons.get(&lib.games[0], &exe).unwrap();
    assert_eq!(icon.pixels[4], Color32::RED);
    file(&path, b"WIBN");
    assert!(icons.get(&lib.games[0], &exe).is_none());
}
