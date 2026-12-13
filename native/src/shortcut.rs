//! Build an ordinary Windows shortcut from the same checked command used by Play.
use crate::{
    art, icons,
    library::{Game, launch::Plan},
    saves, store,
};
use eframe::egui::ColorImage;
use image::{
    ExtendedColorType, RgbaImage,
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::{FilterType, overlay, resize},
};
use std::{
    fs,
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{HSTRING, Interface},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn create(
    plan: &Plan,
    game: &Game,
    legacy: &Path,
    location: &store::Location,
) -> Result<String> {
    let command = plan.command()?;
    let desktop = match location {
        store::Location::User => dirs::desktop_dir().ok_or("Windows desktop is unavailable.")?,
        store::Location::Temporary(dir) => dir.path().join("Desktop"),
    };
    let root = location.root().ok_or("Local AppData is unavailable.")?;
    let icon = saves::Icons::default()
        .get(game, &plan.executable)
        .or_else(|| icons::game(game.first_disc(), game.system))
        .or_else(|| art::imported_icon(game))
        .or_else(|| {
            let db = store::Store::reader(&root.join("library.sqlite3")).ok()?;
            art::decode(&db.cover(&game.path)?)
        })
        .or_else(|| art::local(game, legacy, Some(&root)).0)
        .map(|image| save_icon(image, &root.join("shortcut-icons")))
        .transpose()?;

    // Save beside the destination so publishing the link is an atomic rename,
    // even when Windows has redirected the desktop to another drive.
    let mut link = tempfile::Builder::new()
        .suffix(".lnk")
        .tempfile_in(&desktop)?
        .into_temp_path();
    write_link(&link, &command, icon.as_deref())?;
    let stem = filename(&game.name);
    for i in 1..=999 {
        let name = if i == 1 {
            format!("{stem}.lnk")
        } else {
            format!("{stem} ({i}).lnk")
        };
        match link.persist_noclobber(desktop.join(&name)) {
            Ok(()) => return Ok(name),
            Err(err) if err.error.kind() == io::ErrorKind::AlreadyExists => link = err.path,
            Err(err) => return Err(err.into()),
        }
    }
    Err("Too many shortcuts have the same name. Rename this game first.".into())
}

fn filename(title: &str) -> String {
    let mut stem = String::new();
    let mut len = 0;
    for ch in title.trim().chars() {
        len += ch.len_utf16();
        if len > 100 {
            break;
        }
        if ch.is_control() || r#"<>:"/\|?*"#.contains(ch) {
            stem.push('_');
        } else {
            stem.push(ch);
        }
    }
    let stem = stem.trim_matches([' ', '.']);
    if stem.is_empty() {
        return "Addedami game".into();
    }
    if crate::catalog::windows_device(stem) {
        return format!("_{stem}");
    }
    stem.to_owned()
}

fn save_icon(image: ColorImage, folder: &Path) -> Result<PathBuf> {
    let pixels = image
        .pixels
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    let source = RgbaImage::from_raw(image.width() as u32, image.height() as u32, pixels)
        .ok_or("Invalid icon pixels.")?;
    let longest = source.width().max(source.height());
    let mut frames = Vec::new();
    for size in [16, 32, 48, 64, 128, 256] {
        // Preserve transparent edges and the sharp pixels of small memory-card art.
        let filter = if longest <= 64 && size >= longest {
            FilterType::Nearest
        } else {
            FilterType::Triangle
        };
        let w = (source.width() * size / longest).max(1);
        let h = (source.height() * size / longest).max(1);
        let mut square = RgbaImage::new(size, size);
        overlay(
            &mut square,
            &resize(&source, w, h, filter),
            ((size - w) / 2).into(),
            ((size - h) / 2).into(),
        );
        frames.push(IcoFrame::as_png(
            &square,
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    let mut bytes = Vec::new();
    IcoEncoder::new(&mut bytes).encode_images(&frames)?;
    fs::create_dir_all(folder)?;
    // Keep icons independent of thumbnail cache eviction. Only share identical files.
    let path = folder.join(format!("{:08x}.ico", crc32fast::hash(&bytes)));
    let mut temp = tempfile::Builder::new()
        .suffix(".ico")
        .tempfile_in(folder)?;
    temp.write_all(&bytes)?;
    match temp.into_temp_path().persist_noclobber(&path) {
        Ok(()) => Ok(path),
        Err(err) if err.error.kind() == io::ErrorKind::AlreadyExists => {
            if fs::read(&path)? == bytes {
                Ok(path)
            } else {
                Ok(err.path.keep()?)
            }
        }
        Err(err) => Err(err.into()),
    }
}

struct Apartment;

impl Apartment {
    fn open() -> windows::core::Result<Self> {
        // SAFETY: Each shortcut runs on its own worker. Balance both S_OK and S_FALSE.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: The worker drops its COM interfaces before leaving this apartment.
        unsafe { CoUninitialize() };
    }
}

fn write_link(file: &Path, command: &Command, icon: Option<&Path>) -> Result<()> {
    let mut arguments = Vec::new();
    for arg in command.get_args() {
        let wide: Vec<_> = arg.encode_wide().collect();
        if wide.contains(&u16::from(b'"')) || wide.contains(&0) {
            return Err("Invalid emulator argument.".into());
        }
        if !arguments.is_empty() {
            arguments.push(u16::from(b' '));
        }
        // The Windows shell expands %NAME% even inside quotes in .lnk arguments.
        // Put paired percent signs outside the quoted spans. Windows argv parsing
        // joins adjacent spans into one literal argument without the quotes.
        let percent = u16::from(b'%');
        let paired = wide.iter().filter(|&&c| c == percent).nth(1).is_some();
        for (i, part) in wide.split(|&c| paired && c == percent).enumerate() {
            if i > 0 {
                arguments.push(percent);
            }
            arguments.push(u16::from(b'"'));
            arguments.extend_from_slice(part);
            // Double trailing backslashes before each closing quote.
            arguments.extend(part.iter().rev().take_while(|&&c| c == u16::from(b'\\')));
            arguments.push(u16::from(b'"'));
        }
    }
    let dir = command
        .get_current_dir()
        .ok_or("Missing emulator folder.")?;
    let _apartment = Apartment::open()?;
    // SAFETY: All strings remain alive through the corresponding call. The
    // target is the validated executable, with no command shell involved.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(command.get_program()))?;
        link.SetWorkingDirectory(&HSTRING::from(dir))?;
        link.SetArguments(&HSTRING::from_wide(&arguments))?;
        if let Some(icon) = icon {
            link.SetIconLocation(&HSTRING::from(icon), 0)?;
        }
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(file), true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
