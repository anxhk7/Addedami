use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=windows/app.rc");
    println!("cargo:rerun-if-changed=../src/assets/icons/Addedami-DD.ico");

    if env::var("CARGO_CFG_TARGET_ENV").unwrap() != "msvc" {
        return;
    }
    let target = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let sdk = find_msvc_tools::find_windows_sdk(&target).expect("Install the Windows SDK");
    let rc = sdk
        .path()
        .map(|dir| dir.join("rc.exe"))
        .find(|p| p.is_file())
        .expect("Windows SDK resource compiler not found");
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("addedami.res");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.split(['-', '+']).next().unwrap().replace('.', ",");
    let status = Command::new(rc)
        .args([
            "/nologo",
            "/d",
            &format!("VERSION_NUMBERS={numbers},0"),
            "/d",
            &format!("VERSION_TEXT=\"{version}\""),
            "/fo",
        ])
        .arg(&res)
        .arg("windows/app.rc")
        .status()
        .expect("Could not start rc.exe");
    assert!(status.success(), "Could not compile Windows resources");
    println!("cargo:rustc-link-arg-bin=addedami={}", res.display());
}
