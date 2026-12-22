use super::{Emulator, Library, Program, Runner, archive, catalog, sets::Playlist, tracks};
use std::{
    fs, io,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::WaitForSingleObject,
};

// Capture the selected files before handing work to a background thread.
// A rescan or reorder must never change which program or game is started.
#[derive(Clone)]
pub struct Plan {
    pub emulator: &'static Emulator,
    pub flags: Vec<String>,
    pub core: Option<crate::retroarch::Core>,
    pub executable: PathBuf,
    pub game: PathBuf,
    pub system: &'static str,
    pub program: Option<Arc<Program>>,
    archive: Option<archive::Member>,
    staging: Option<PathBuf>,
    playlist: Option<(PathBuf, Arc<[PathBuf]>)>,
}

impl Library {
    pub fn plan(&self, index: usize) -> Result<Plan, String> {
        let game = self
            .games
            .get(index)
            .ok_or("Game is no longer in the library")?;
        let install = match &game.runner {
            Runner::Emulator(index) => self
                .installs
                .get(*index)
                .ok_or("Emulator is no longer available")?,
            Runner::Program(program)
            | Runner::Store {
                client: program, ..
            } => {
                return Ok(Plan {
                    emulator: &catalog::WINDOWS,
                    flags: vec![],
                    core: None,
                    executable: program.target.clone(),
                    game: game.path.clone(),
                    system: game.system,
                    program: Some(program.clone()),
                    archive: None,
                    staging: None,
                    playlist: None,
                });
            }
        };
        let mut playlist = None;
        let target = if let Some(member) = &game.archive {
            &member.path
        } else if let Some(disc) = game.start_disc {
            game.discs
                .get(disc)
                .ok_or("Disc is no longer available. Scan again.")?
        } else if catalog::playlist(&game.path) {
            playlist = Some((game.path.clone(), game.discs.clone()));
            if game.native_playlist(install) {
                &game.path
            } else {
                game.first_disc()
            }
        } else {
            &game.path
        };
        Ok(Plan {
            emulator: install.emu,
            flags: game
                .launch
                .flags(install.emu)?
                .into_iter()
                .map(str::to_owned)
                .collect(),
            core: install.core(game.core).cloned(),
            executable: install.path.clone(),
            game: target.to_owned(),
            archive: game.archive.clone(),
            staging: self
                .database
                .as_deref()
                .and_then(Path::parent)
                .map(|p| p.join("roms")),
            playlist,
            system: game.system,
            program: None,
        })
    }
}

fn require_file(path: &Path, label: &str, advice: &str) -> Result<(), String> {
    let problem = match fs::metadata(path) {
        Ok(meta) if meta.is_file() => return Ok(()),
        Ok(_) => "is not a file".to_string(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "is missing or moved".to_string(),
        Err(e) => format!("could not be checked ({e})"),
    };
    Err(format!("{label} {problem} at {}. {advice}", path.display()))
}

impl Plan {
    pub fn rom_folder(&self) -> Option<PathBuf> {
        let member = self.archive.as_ref()?;
        if member.direct(self.emulator) {
            return None;
        }
        Some(member.folder(self.staging.as_deref()?))
    }

    pub fn check(&self) -> Result<(), String> {
        self.checked_reader().map(drop)
    }

    fn checked_reader(&self) -> Result<Option<archive::Reader>, String> {
        if let Some(program) = &self.program {
            check_program(program)?;
            return Ok(None);
        }
        if !self.executable.is_absolute()
            || catalog::identify(&self.executable).map(|e| e.id) != Some(self.emulator.id)
        {
            return Err("Choose the correct executable in Emulators & folders.".into());
        }
        let content = self
            .archive
            .as_ref()
            .map_or(self.game.as_path(), |m| Path::new(&m.name));
        let compatible = match (&self.core, self.emulator.id) {
            (Some(core), "retroarch") => core.accepts(self.system, content),
            (None, _) => self.emulator.systems.contains(&self.system),
            _ => false,
        };
        if !self.game.is_absolute() || !compatible || !catalog::accepts(self.system, content) {
            return Err("Check the game’s console and emulator match.".into());
        }
        require_file(
            &self.executable,
            self.emulator.name,
            "Check Emulators & folders.",
        )?;
        if let Some(core) = &self.core {
            core.check(&self.executable)?;
        }
        if let Some((path, expected)) = &self.playlist {
            if !Playlist::read(path)?
                .is_some_and(|list| list.discs == *expected && list.systems.contains(&self.system))
            {
                return Err("The playlist changed. Scan again before playing.".into());
            }
        } else if catalog::playlist(&self.game) {
            return Err("Scan again to check this playlist.".into());
        }
        require_file(
            &self.game,
            "Game file",
            "Reconnect its folder and scan again.",
        )?;
        if let Some(member) = &self.archive {
            if self.game != member.path {
                return Err("Check the archive path and scan again.".into());
            }
            return member.open().map(Some);
        }
        if let Some(files) = tracks(&self.game) {
            if files.is_empty() {
                return Err(
                    "Could not read a complete track list. Check the disc sheet and its filenames."
                        .into(),
                );
            }
            for track in files {
                require_file(
                    &track,
                    "Disc track",
                    "Keep every track beside the disc sheet.",
                )?;
            }
        }
        Ok(None)
    }

    pub(crate) fn command(&self) -> Result<Command, String> {
        if self
            .archive
            .as_ref()
            .is_some_and(|m| !m.direct(self.emulator))
        {
            return Err(
                "A desktop shortcut cannot extract this ROM. Play it from Addedami.".into(),
            );
        }
        self.check()?;
        self.command_for(&self.game)
    }

    fn command_for(&self, target: &Path) -> Result<Command, String> {
        if let Some(program) = &self.program {
            let mut command = Command::new(&program.target);
            command
                .current_dir(program.start_in())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            // Passed through as the shortcut stored them, as Windows would.
            if !program.arguments.is_empty() {
                command.raw_arg(&program.arguments);
            }
            return Ok(command);
        }
        let mut command = Command::new(&self.executable);
        command.current_dir(self.executable.parent().ok_or("Missing emulator folder")?);
        if let Some(core) = &self.core {
            command.arg("-L").arg(&core.path);
        }
        command
            .args(&self.flags)
            .arg(target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(command)
    }

    pub fn start(&self) -> Result<(), String> {
        if self.program.is_some() {
            return self.start_program(1000);
        }
        let reader = self.checked_reader()?;
        let staged = match (&self.archive, reader) {
            (Some(member), Some(reader)) if !member.direct(self.emulator) => {
                let root = self
                    .staging
                    .as_deref()
                    .ok_or("Local ROM storage unavailable.")?;
                Some(reader.stage(member, root, self.emulator.id)?)
            }
            _ => None,
        };
        let target = staged.as_ref().map_or(&self.game, |s| &s.path);
        let mut child = self
            .command_for(target)?
            .spawn()
            .map_err(|e| start_error(self.emulator.name, e))?;
        // Match the 0.3.0 startup window. A successful early exit can mean
        // another instance accepted the game. Leave running emulators alone.
        // SAFETY: child owns the process handle for the entire bounded wait.
        match unsafe { WaitForSingleObject(child.as_raw_handle(), 1000) } {
            WAIT_TIMEOUT => {
                if let Some(rom) = staged {
                    std::thread::spawn(move || {
                        if child.wait().is_err() {
                            rom.defer_cleanup();
                        }
                    });
                }
                Ok(())
            }
            WAIT_OBJECT_0 => {
                let status = child.wait().map_err(|e| e.to_string())?;
                if status.success() {
                    // The recipient can open the ROM after the sender exits.
                    // Leave its lifetime to the same cleanup as an interrupted session.
                    if let Some(rom) = staged {
                        rom.defer_cleanup();
                    }
                    Ok(())
                } else {
                    Err(format!(
                        "{} closed during startup ({status}). Check Launch details and the emulator’s setup.",
                        self.emulator.name
                    ))
                }
            }
            _ => {
                let error = io::Error::last_os_error();
                if let Some(rom) = staged {
                    rom.defer_cleanup();
                }
                Err(format!("Could not check emulator startup. {error}"))
            }
        }
    }
}

impl Program {
    pub fn start_in(&self) -> &Path {
        self.start_in
            .as_deref()
            .or_else(|| self.target.parent())
            .unwrap_or(&self.target)
    }
}

pub fn check_program(program: &Program) -> Result<(), String> {
    if !program.target.is_absolute()
        || !program
            .target
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
    {
        return Err("Add this program again from its .exe or shortcut.".into());
    }
    require_file(&program.target, "Program", "Add it again if it moved.")?;
    if !program.start_in().is_dir() {
        return Err(format!(
            "Start folder is missing at {}. Add the program again.",
            program.start_in().display()
        ));
    }
    Ok(())
}

/// Windows refuses to start a program whose manifest asks for administrator rights.
const ERROR_ELEVATION_REQUIRED: i32 = 740;
/// Windows refuses to start a program in a folder path over 258 characters.
const ERROR_DIRECTORY: i32 = 267;

fn start_error(name: &str, e: io::Error) -> String {
    match e.raw_os_error() {
        // The folder was just checked, so its length is what Windows refused.
        Some(ERROR_DIRECTORY) => format!(
            "Windows could not start {name}. Its folder path is too long. Move it to a shorter one."
        ),
        _ => format!("Windows could not start {name}. {e}"),
    }
}

impl Plan {
    /// `wait_ms` is how long an error exit still counts as a failed start.
    pub(crate) fn start_program(&self, wait_ms: u32) -> Result<(), String> {
        self.check()?;
        let mut child =
            self.command_for(&self.game)?
                .spawn()
                .map_err(|e| match e.raw_os_error() {
                    Some(ERROR_ELEVATION_REQUIRED) => {
                        "It needs administrator rights. Open its menu and choose Manage, then Launch as administrator.".into()
                    }
                    _ => start_error("it", e),
                })?;
        // A launcher that hands off and exits cleanly is fine. Only an error
        // exit inside the wait is reported; Addedami waits one second.
        // SAFETY: child owns the process handle for the entire bounded wait.
        if unsafe { WaitForSingleObject(child.as_raw_handle(), wait_ms) } == WAIT_OBJECT_0 {
            let status = child.wait().map_err(|e| e.to_string())?;
            // Explorer reports an error even when it opened what it was given.
            let explorer = self
                .executable
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"));
            if !status.success() && !explorer {
                return Err(format!("It closed during startup ({status})."));
            }
        }
        Ok(())
    }
}
