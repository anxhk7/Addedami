use crate::library::Program;
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::Path,
};
use windows::{
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{
            Shell::{
                Common::ITEMIDLIST, ILCreateFromPathW, ILFree, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
                SHOpenFolderAndSelectItems, ShellExecuteExW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR},
};

struct Apartment;

impl Apartment {
    fn open() -> Result<Self, String> {
        // SAFETY: Called on a dedicated worker thread; CoUninitialize balances S_OK and S_FALSE.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
                .ok()
                .map_err(|e| e.to_string())?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: All shell objects have been released before leaving this apartment.
        unsafe { CoUninitialize() };
    }
}

struct Pidl(*mut ITEMIDLIST);

impl Drop for Pidl {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Allocated by ILCreateFromPathW and owned exclusively by this guard.
            unsafe { ILFree(Some(self.0.cast_const())) };
        }
    }
}

fn backslash_path(path: &Path) -> OsString {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .map(|c| {
            if c == u16::from(b'/') {
                u16::from(b'\\')
            } else {
                c
            }
        })
        .collect();
    OsString::from_wide(&wide)
}

/// Opens File Explorer with `path` selected (either a file in its folder or a
/// folder in its parent).
pub fn show_in_folder(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} could not be found.", path.display()));
    }
    let _apartment = Apartment::open()?;
    let target = HSTRING::from(backslash_path(path));
    // SAFETY: `target` is NUL-terminated for the duration of the call; the returned PIDL is freed by `Pidl`.
    let pidl = Pidl(unsafe { ILCreateFromPathW(&target) });
    if pidl.0.is_null() {
        return Err("Windows could not locate that path.".into());
    }
    // SAFETY: Passing a full item PIDL with `apidl = None` opens its parent folder and selects it.
    unsafe { SHOpenFolderAndSelectItems(pidl.0, None, 0) }.map_err(|e| e.to_string())
}

#[derive(Debug, PartialEq, Eq)]
pub enum RunAs {
    Canceled,
    Failed(String),
}

/// Starts an added program elevated via ShellExecuteExW (`runas`).
pub fn run_as_admin(program: &Program) -> Result<(), RunAs> {
    if !program.target.is_file() {
        return Err(RunAs::Failed(format!(
            "It isn't at {} anymore. It may have been moved or deleted.",
            program.target.display()
        )));
    }
    let _apartment = Apartment::open().map_err(RunAs::Failed)?;
    let verb = HSTRING::from("runas");
    let file = HSTRING::from(backslash_path(&program.target));
    let params = (!program.arguments.is_empty()).then(|| HSTRING::from(&program.arguments));
    let dir = HSTRING::from(backslash_path(program.start_in()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: params
            .as_ref()
            .map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: All HSTRING buffers live across ShellExecuteExW; no command shell is invoked.
    unsafe { ShellExecuteExW(&mut info) }.map_err(|err| {
        if err.code() == ERROR_CANCELLED.to_hresult() {
            RunAs::Canceled
        } else {
            RunAs::Failed(err.message())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn missing_targets_fail_without_invoking_shell() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("Gone.exe");
        assert!(show_in_folder(&missing).is_err());

        let program = Program {
            target: missing,
            arguments: String::new(),
            start_in: None,
        };
        assert!(matches!(run_as_admin(&program), Err(RunAs::Failed(_))));

        // A folder is not a file either.
        let folder = Program {
            target: dir.path().to_owned(),
            arguments: String::new(),
            start_in: None,
        };
        assert!(matches!(run_as_admin(&folder), Err(RunAs::Failed(_))));
    }

    #[test]
    fn backslash_path_normalizes_separators() {
        assert_eq!(
            backslash_path(&PathBuf::from("C:/Games/Test/app.exe")),
            OsString::from(r"C:\Games\Test\app.exe")
        );
    }
}
