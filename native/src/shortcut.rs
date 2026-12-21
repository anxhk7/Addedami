//! Build an ordinary Windows shortcut from the same checked command used by Play.
use crate::{
    art, icons,
    library::{self, Game, Program, launch::Plan},
    saves, store,
};
use eframe::egui::ColorImage;
use image::{
    ExtendedColorType, RgbaImage,
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::{FilterType, overlay, resize},
};
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST,
            FOS_NODEREFERENCELINKS, FileOpenDialog, IFileOpenDialog, IShellLinkW,
            SIGDN_FILESYSPATH, ShellLink,
        },
    },
    core::{HSTRING, Interface, w},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn create(
    plan: &Plan,
    game: &Game,
    legacy: &Path,
    location: &store::Location,
) -> Result<PathBuf> {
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
            art::decode(&db.cover(&game.saved_as())?)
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
            Ok(()) => return Ok(desktop.join(name)),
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

/// The programs read, each with the file added, and a note per file skipped.
pub type Added = (Vec<(PathBuf, Program)>, Vec<String>);

/// Reads each added .exe or .lnk into what Play starts. A shortcut is read
/// once, so a later change to it needs it added again.
pub fn programs(paths: &[PathBuf]) -> Result<Added> {
    let _apartment = Apartment::open()?;
    let mut programs = vec![];
    let mut skipped = vec![];
    for path in paths {
        match program(path) {
            Ok(program) => programs.push((path.clone(), program)),
            Err(reason) => skipped.push(format!("Skipped {}. {reason}", path.display())),
        }
    }
    if programs.is_empty() {
        return Err(skipped.join(" ").into());
    }
    Ok((programs, skipped))
}

fn program(path: &Path) -> std::result::Result<Program, String> {
    if !library::program_file(path) || path.to_str().is_none() {
        return Err("Choose a program (.exe) or a shortcut to one (.lnk).".into());
    }
    let mut program = if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
    {
        // SAFETY: Called inside the apartment opened by `programs`.
        unsafe { read_link(path) }.map_err(|e| format!("Could not read the shortcut. {e}"))?
    } else {
        Program {
            target: path.to_owned(),
            arguments: String::new(),
            start_in: None,
        }
    };
    // Store apps and shell items have no file to point at.
    if program.target.as_os_str().is_empty() {
        return Err("It doesn't open a program file.".into());
    }
    if !program
        .target
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
        || program.target.to_str().is_none()
    {
        return Err(format!(
            "It opens {}, which isn't a program (.exe).",
            program.target.display()
        ));
    }
    // A start folder written with %VARIABLES% can't be checked here; the
    // program's own folder is what most shortcuts use anyway.
    program.start_in = program
        .start_in
        .filter(|dir| dir.is_absolute() && dir.to_str().is_some());
    if let Some(dir) = &program.start_in
        && !dir.is_dir()
    {
        return Err(format!("Its start folder {} is missing.", dir.display()));
    }
    library::launch::check_program(&program)?;
    Ok(program)
}

/// The usual file picker hands back a shortcut's target, losing its
/// arguments, so this one keeps the .lnk itself. None when cancelled.
pub fn pick_programs() -> Option<Vec<PathBuf>> {
    let _apartment = Apartment::open().ok()?;
    // SAFETY: Interfaces live inside the apartment, and each returned string
    // is copied before it is freed.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog
            .SetOptions(
                dialog.GetOptions().ok()?
                    | FOS_ALLOWMULTISELECT
                    | FOS_FILEMUSTEXIST
                    | FOS_NODEREFERENCELINKS,
            )
            .ok()?;
        dialog
            .SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: w!("Programs and shortcuts"),
                pszSpec: w!("*.exe;*.lnk"),
            }])
            .ok()?;
        dialog.SetTitle(w!("Add programs")).ok()?;
        dialog.Show(None).ok()?;
        let items = dialog.GetResults().ok()?;
        let mut paths = vec![];
        for i in 0..items.GetCount().ok()? {
            let name = items
                .GetItemAt(i)
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?;
            let path = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            paths.push(PathBuf::from(path.ok()?));
        }
        Some(paths)
    }
}

unsafe fn read_link(path: &Path) -> Result<Program> {
    let text = |buffer: &[u16]| {
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        OsString::from_wide(&buffer[..end])
    };
    let mut buffer = vec![0u16; 32768];
    // SAFETY: The buffer outlives each call, and the link is only read.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(path), STGM_READ)?;
        // Each call can succeed without writing, so clear what the last one left.
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0)?;
        let target = PathBuf::from(text(&buffer));
        buffer[0] = 0;
        link.GetArguments(&mut buffer)?;
        let arguments = text(&buffer)
            .into_string()
            .map_err(|_| "Its arguments aren't valid text.")?;
        buffer[0] = 0;
        link.GetWorkingDirectory(&mut buffer)?;
        let start_in = text(&buffer);
        Ok(Program {
            target,
            arguments,
            start_in: (!start_in.is_empty()).then(|| PathBuf::from(start_in)),
        })
    }
}

#[cfg(test)]
/// A shortcut as Explorer saves one: arguments stored as written, unquoted.
pub(crate) fn program_link(
    link: &Path,
    target: &Path,
    arguments: &str,
    start_in: &Path,
) -> Result<()> {
    let _apartment = Apartment::open()?;
    // SAFETY: Writes only our temporary file; the strings outlive each call.
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(target))?;
        shell.SetArguments(&HSTRING::from(arguments))?;
        shell.SetWorkingDirectory(&HSTRING::from(start_in))?;
        shell
            .cast::<IPersistFile>()?
            .Save(&HSTRING::from(link), true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
