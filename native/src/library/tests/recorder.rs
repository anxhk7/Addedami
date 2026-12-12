// Standalone test process for the Windows profile, card and desktop shortcut checks.
#![windows_subsystem = "windows"]

use std::{env, fs, process};

fn main() {
    let folder = env::current_exe().unwrap().parent().unwrap().to_owned();
    let args = env::args().skip(1).collect::<Vec<_>>().join("\n");
    let log = format!("{}\n{args}", env::current_dir().unwrap().display());
    fs::write(folder.join("received.txt"), log).unwrap();
    if folder.join("fail").exists() {
        process::exit(17);
    }
    if folder.join("stay-open").exists() {
        std::thread::sleep(std::time::Duration::from_millis(1300));
        fs::write(folder.join("finished"), []).unwrap();
        process::exit(19);
    }
}
