use std::path::Path;
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "Addedami";

fn format_command(exe: &Path) -> Result<String, String> {
    let text = exe
        .to_str()
        .ok_or("Could not read Addedami's executable path.")?;
    Ok(format!("\"{text}\""))
}

fn matches_exe(value: &str, exe: &Path) -> bool {
    let Some(exe) = exe.to_str() else {
        return false;
    };
    let trimmed = value.trim().trim_matches('"');
    !trimmed.is_empty() && trimmed.to_lowercase() == exe.to_lowercase()
}

fn is_approved(bytes: Option<&[u8]>) -> bool {
    // Task Manager writes an odd first byte (e.g. 0x03) when a startup item is disabled.
    bytes.and_then(|b| b.first()).is_none_or(|b| b % 2 == 0)
}

fn is_enabled(run_value: Option<&str>, approved: Option<&[u8]>, exe: &Path) -> bool {
    run_value.is_some_and(|v| matches_exe(v, exe)) && is_approved(approved)
}

pub fn enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_value: Option<String> = hkcu
        .open_subkey(RUN_KEY)
        .ok()
        .and_then(|key| key.get_value(VALUE).ok());
    let approved: Option<Vec<u8>> = hkcu
        .open_subkey(APPROVED_KEY)
        .ok()
        .and_then(|key| key.get_raw_value(VALUE).ok())
        .map(|raw| raw.bytes);
    is_enabled(run_value.as_deref(), approved.as_deref(), &exe)
}

pub fn set(on: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if on {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Could not find Addedami's executable: {e}"))?;
        let command = format_command(&exe)?;
        let (run, _) = hkcu
            .create_subkey(RUN_KEY)
            .map_err(|e| format!("Could not open Windows sign-in settings: {e}"))?;
        run.set_value(VALUE, &command)
            .map_err(|e| format!("Could not save sign-in setting: {e}"))?;
        delete_if_present(&hkcu, APPROVED_KEY, VALUE)
            .map_err(|e| format!("Could not reset Task Manager startup state: {e}"))?;
    } else {
        delete_if_present(&hkcu, RUN_KEY, VALUE)
            .map_err(|e| format!("Could not clear sign-in setting: {e}"))?;
    }
    Ok(())
}

fn delete_if_present(root: &RegKey, subkey: &str, value: &str) -> std::io::Result<()> {
    let key = match root.open_subkey_with_flags(subkey, KEY_SET_VALUE) {
        Ok(key) => key,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err),
    };
    match key.delete_value(value) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_quoted_executable_path() {
        let exe = Path::new(r"C:\Users\Player\AppData\Local\Programs\Addedami\addedami.exe");
        assert_eq!(
            format_command(exe).unwrap(),
            r#""C:\Users\Player\AppData\Local\Programs\Addedami\addedami.exe""#
        );
    }

    #[test]
    fn matches_run_value_case_insensitively_with_or_without_quotes() {
        let exe = Path::new(r"C:\Users\Player\Programs\addedami.exe");
        assert!(matches_exe(
            r#""C:\Users\Player\Programs\addedami.exe""#,
            exe
        ));
        assert!(matches_exe(
            r#""c:\users\player\programs\ADDEDAMI.EXE""#,
            exe
        ));
        assert!(matches_exe(r"C:\Users\Player\Programs\addedami.exe", exe));
        assert!(matches_exe(
            r#"  "C:\Users\Player\Programs\addedami.exe"  "#,
            exe
        ));
        assert!(!matches_exe("", exe));
        assert!(!matches_exe(r#""""#, exe));
        assert!(!matches_exe(
            r#""C:\Users\Player\Programs\addedami.exe" --minimized"#,
            exe
        ));
        assert!(!matches_exe(r#""D:\Other\addedami.exe""#, exe));
    }

    #[test]
    fn approved_reflects_task_manager_toggle() {
        assert!(is_approved(None));
        assert!(is_approved(Some(&[])));
        assert!(is_approved(Some(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(is_approved(Some(&[0x06, 0, 0, 0])));
        assert!(!is_approved(Some(&[0x03, 0, 0, 0, 1, 2, 3, 4])));
        assert!(!is_approved(Some(&[0x01])));
        assert!(!is_approved(Some(&[0x07, 0])));
    }

    #[test]
    fn enabled_requires_both_matching_run_entry_and_approval() {
        let exe = Path::new(r"C:\Apps\addedami.exe");
        let cmd = r#""C:\Apps\addedami.exe""#;
        assert!(is_enabled(Some(cmd), None, exe));
        assert!(is_enabled(Some(cmd), Some(&[0x02, 0, 0, 0]), exe));
        assert!(!is_enabled(Some(cmd), Some(&[0x03, 0, 0, 0]), exe));
        assert!(!is_enabled(None, None, exe));
        assert!(!is_enabled(Some(r#""C:\Other\addedami.exe""#), None, exe));
    }
}
