//! Keep emulator sidecars in a stable folder. Only a recorded ROM that still
//! matches the file we staged is eligible for deletion.
use super::{MEMORY_KIB, Member, Reader, catalog, error, key, rom, safe_name};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_NO_MORE_FILES, GetLastError, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_DELETE_ON_CLOSE},
    System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    },
};

fn hash(path: &Path) -> u32 {
    crc32fast::hash(key(path).as_bytes())
}

impl Member {
    pub(in crate::library) fn folder(&self, root: &Path) -> PathBuf {
        let name = Path::new(&self.name);
        let title: String = name
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(48)
            .collect();
        // The archive can move or be repacked. Keep same-named revisions and
        // different internal paths separate, independent of the outer path.
        root.join(format!(
            "{title} - {:08x}-{:08x}-{:x}",
            hash(name),
            self.crc.unwrap_or_default(),
            self.size
        ))
    }
}

fn directory(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
}

fn reserve(dir: &Path) -> io::Result<File> {
    File::options()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(dir.with_added_extension("playing"))
}

#[derive(Serialize, Deserialize)]
struct Record {
    member: Member,
    emulator: String,
    created: u64,
    modified: u64,
}

impl Record {
    fn matches(&self, meta: &fs::Metadata) -> bool {
        meta.is_file()
            && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
            && meta.len() == self.member.size
            && meta.creation_time() == self.created
            && meta.last_write_time() == self.modified
    }

    fn remove(&self, path: &Path) {
        let Some(dir) = path.parent() else {
            return;
        };
        if !directory(dir) {
            if matches!(dir.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound) {
                let _ = fs::remove_file(dir.with_added_extension("json"));
            }
            return;
        }
        match path.symlink_metadata() {
            Ok(meta) if self.matches(&meta) => {
                if fs::remove_file(path).is_err() {
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return,
        }
        let _ = fs::remove_file(dir.with_added_extension("json"));
        // Non-recursive: leave saves, settings and any other files alone.
        let _ = fs::remove_dir(dir);
    }
}

pub(in crate::library) struct Staged {
    pub path: PathBuf,
    record: Option<Record>,
    _lease: File,
}

impl Staged {
    pub fn defer_cleanup(mut self) {
        self.record = None;
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if let Some(record) = &self.record {
            record.remove(&self.path);
        }
    }
}

impl Reader {
    pub fn stage(mut self, member: &Member, root: &Path, emulator: &str) -> Result<Staged, String> {
        let name = Path::new(&member.name);
        let dir = member.folder(root);
        fs::create_dir_all(root).map_err(error)?;
        if !directory(root) {
            return Err("The ROM storage folder is a link.".into());
        }
        let lease = reserve(&dir)
            .map_err(|e| format!("Could not reserve the ROM folder. Is the game running? {e}"))?;
        // Extract in the same filesystem before publishing the named copy.
        let mut temp = tempfile::NamedTempFile::new_in(root).map_err(error)?;
        self.extract(member, temp.as_file_mut(), MEMORY_KIB)?;
        // Preserve saves from the earlier preview when the old location is known.
        let old = root.join(format!("{:08x}-{:08x}", hash(&member.path), hash(name)));
        if !dir.exists() && directory(&old) {
            let _old_lease = reserve(&old).map_err(error)?;
            fs::rename(old, &dir).map_err(error)?;
        }
        fs::create_dir_all(&dir).map_err(error)?;
        if !directory(&dir) {
            return Err("The temporary ROM folder is a link.".into());
        }
        let path = dir.join(name.file_name().ok_or("Missing ROM name")?);
        let marker_path = dir.with_added_extension("json");
        // A manually removed ROM may leave its record behind. Clear only a
        // matching record, while holding the lease and before publishing.
        if matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
            && let Some(previous) = read_record(&marker_path)
            && previous.member.name == member.name
            && previous.member.folder(root) == dir
        {
            fs::remove_file(&marker_path).map_err(error)?;
        }
        let reused = match temp.persist_noclobber(&path) {
            Ok(_) => false,
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                if !same_copy(&path, e.file.path()).map_err(error)? {
                    return Err(format!(
                        "Move the existing file before playing. {}",
                        path.display()
                    ));
                }
                true
            }
            Err(e) => return Err(error(e)),
        };
        let meta = path.symlink_metadata().map_err(error)?;
        let record = Record {
            member: member.clone(),
            emulator: emulator.to_owned(),
            created: meta.creation_time(),
            modified: meta.last_write_time(),
        };
        let deferred = reused && marker_path.exists();
        if deferred {
            // A second sender must not take ownership from a handoff that
            // may still be running, even when the new launch fails.
            let previous = read_record(&marker_path).ok_or("Invalid temporary ROM record.")?;
            if previous.emulator != emulator || !previous.matches(&meta) {
                return Err(
                    "The previous ROM session needs cleanup. Close the emulator and scan again."
                        .into(),
                );
            }
        }
        let publish = || -> io::Result<()> {
            let mut marker = tempfile::NamedTempFile::new_in(root)?;
            serde_json::to_writer(&mut marker, &record)?;
            if deferred {
                marker.persist(&marker_path)?;
            } else {
                marker.persist_noclobber(&marker_path)?;
            }
            Ok(())
        };
        if let Err(err) = publish() {
            if !reused {
                let _ = fs::remove_file(&path);
            }
            return Err(error(err));
        }
        Ok(Staged {
            path,
            record: (!deferred).then_some(record),
            _lease: lease,
        })
    }
}

// A sender may have exited while the existing instance is still playing.
// Be conservative if Windows cannot provide a complete snapshot.
fn running_emulators() -> Option<HashSet<&'static str>> {
    let mut running = HashSet::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the snapshot is closed here, entry is sized and valid for each call.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let end = entry
                .szExeFile
                .iter()
                .position(|ch| *ch == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if let Some(emu) = catalog::identify(Path::new(&name)) {
                running.insert(emu.id);
            }
            more = Process32NextW(snapshot, &mut entry);
        }
        let complete = GetLastError() == ERROR_NO_MORE_FILES;
        CloseHandle(snapshot);
        complete.then_some(running)
    }
}

fn read_record(path: &Path) -> Option<Record> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file()
        || meta.len() > 8192
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    {
        return None;
    }
    serde_json::from_reader(File::open(path).ok()?.take(8192)).ok()
}

pub(in crate::library) fn cleanup(root: &Path) {
    sweep(root, running_emulators)
}

pub(in crate::library) fn sweep(root: &Path, snapshot: impl Fn() -> Option<HashSet<&'static str>>) {
    if !directory(root) {
        return;
    }
    let Ok(entries) = root.read_dir() else { return };
    let mut running = None;
    for entry in entries.flatten() {
        let marker = entry.path();
        if !marker.extension().is_some_and(|ext| ext == "json") {
            continue;
        }
        let dir = marker.with_extension("");
        let Ok(_lease) = reserve(&dir) else { continue };
        let Ok(meta) = marker.symlink_metadata() else {
            continue;
        };
        if meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age < Duration::from_secs(60))
        {
            continue;
        }
        let Some(record) = read_record(&marker) else {
            continue;
        };
        let name = Path::new(&record.member.name);
        if !safe_name(&record.member.name)
            || !rom(name)
            || record.member.folder(root) != dir
            || !catalog::EMULATORS.iter().any(|e| e.id == record.emulator)
        {
            continue;
        }
        let Some(active) = running.get_or_insert_with(&snapshot) else {
            return;
        };
        if !active.contains(record.emulator.as_str())
            && let Some(base) = name.file_name()
        {
            record.remove(&dir.join(base));
        }
    }
}

fn same_copy(old: &Path, new: &Path) -> io::Result<bool> {
    let meta = old.symlink_metadata()?;
    if !meta.is_file() || meta.len() != new.metadata()?.len() {
        return Ok(false);
    }
    let mut old = File::open(old)?;
    let mut new = File::open(new)?;
    let mut a = [0; 16384];
    let mut b = [0; 16384];
    loop {
        let n = new.read(&mut a)?;
        if n == 0 {
            return Ok(true);
        }
        old.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Ok(false);
        }
    }
}
