use super::{Emulator, Library, catalog, sets::Playlist, tracks};
use std::{
    fs, io,
    os::windows::io::AsRawHandle,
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
    pub executable: PathBuf,
    pub game: PathBuf,
    pub system: &'static str,
    playlist: Option<(PathBuf, Arc<[PathBuf]>)>,
}

impl Library {
    pub fn plan(&self, index: usize) -> Result<Plan, String> {
        let game = self
            .games
            .get(index)
            .ok_or("Game is no longer in the library")?;
        let install = self
            .installs
            .get(game.install)
            .ok_or("Emulator is no longer available")?;
        let mut playlist = None;
        let target = if let Some(disc) = game.start_disc {
            game.discs
                .get(disc)
                .ok_or("Disc is no longer available. Scan again.")?
        } else if catalog::playlist(&game.path) {
            playlist = Some((game.path.clone(), game.discs.clone()));
            if game.native_playlist(install.emu) {
                &game.path
            } else {
                game.first_disc()
            }
        } else {
            &game.path
        };
        Ok(Plan {
            emulator: install.emu,
            executable: install.path.clone(),
            game: target.to_owned(),
            playlist,
            system: game.system,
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
    pub fn check(&self) -> Result<(), String> {
        if !self.executable.is_absolute()
            || catalog::identify(&self.executable).map(|e| e.id) != Some(self.emulator.id)
        {
            return Err("Choose the correct executable in Emulators & folders.".into());
        }
        if !self.game.is_absolute()
            || !self.emulator.systems.contains(&self.system)
            || !catalog::accepts(self.system, &self.game)
        {
            return Err("Check the game’s console and emulator match.".into());
        }
        require_file(
            &self.executable,
            self.emulator.name,
            "Check Emulators & folders.",
        )?;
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
        Ok(())
    }

    pub(crate) fn command(&self) -> Result<Command, String> {
        self.check()?;
        let mut command = Command::new(&self.executable);
        command
            .current_dir(self.executable.parent().ok_or("Missing emulator folder")?)
            .args(self.emulator.args)
            .arg(&self.game)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(command)
    }

    pub fn start(&self) -> Result<(), String> {
        let mut child = self
            .command()?
            .spawn()
            .map_err(|e| format!("Windows could not start {}. {e}", self.emulator.name))?;
        // Match the 0.3.0 startup window. A successful early exit can mean
        // another instance accepted the game. Leave running emulators alone.
        // SAFETY: child owns the process handle for the entire bounded wait.
        match unsafe { WaitForSingleObject(child.as_raw_handle(), 1000) } {
            WAIT_TIMEOUT => Ok(()),
            WAIT_OBJECT_0 => {
                let status = child.wait().map_err(|e| e.to_string())?;
                if status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "{} closed during startup ({status}). Check Launch details and the emulator’s setup.",
                        self.emulator.name
                    ))
                }
            }
            _ => Err(format!(
                "Could not check emulator startup. {}",
                io::Error::last_os_error()
            )),
        }
    }
}
