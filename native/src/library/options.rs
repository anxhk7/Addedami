use crate::catalog::Emulator;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LaunchSettings {
    pub fullscreen: Option<bool>,
    pub fast_boot: Option<bool>,
    pub arguments: String,
}

// Keep the display controls and the actual command in sync. An empty slice
// means the emulator doesn't have a known switch for this mode.
pub fn display_flags(id: &str, fullscreen: bool) -> &'static [&'static str] {
    match (id, fullscreen) {
        ("duckstation" | "pcsx2" | "snes9x", true) => &["-fullscreen"],
        ("duckstation" | "pcsx2", false) => &["-nofullscreen"],
        ("retroarch" | "mgba" | "cemu", true) => &["-f"],
        ("mgba", false) => &["-C", "fullscreen=0"],
        ("cemu", false) => &["--fullscreen=false"],
        // Dolphin calls System::Main "Dolphin" in command-line config keys.
        ("dolphin", true) => &["-C", "Dolphin.Display.Fullscreen=True"],
        ("dolphin", false) => &["-C", "Dolphin.Display.Fullscreen=False"],
        _ => &[],
    }
}

pub fn boot_choice(id: &str) -> bool {
    matches!(id, "duckstation" | "pcsx2")
}

impl LaunchSettings {
    pub fn extra(&self) -> impl Iterator<Item = &str> {
        self.arguments
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    // Each line is a literal argv element, including any internal spaces.
    // Keep the emulator's required file switch or "--" adjacent to the game.
    pub fn flags(&self, emulator: &Emulator) -> Result<Vec<&str>, &'static str> {
        let id = emulator.id;
        let mut flags = Vec::new();
        if let Some(mode) = self.fullscreen {
            let display = display_flags(id, mode);
            if display.is_empty() {
                return Err("This emulator does not support the saved display option.");
            }
            flags.extend_from_slice(display);
        }
        if let Some(fast) = self.fast_boot {
            if !boot_choice(id) {
                return Err("This emulator does not support the saved boot option.");
            }
            flags.push(if fast { "-fastboot" } else { "-slowboot" });
        }
        if self.arguments.len() > 4096 || self.extra().count() > 64 {
            return Err("Use at most 64 arguments and 4 KB of text.");
        }
        let mut needs_value = false;
        for arg in self.extra() {
            if arg.chars().any(char::is_control) || arg.contains('"') {
                return Err(
                    "Leave out quotes and control characters. Spaces are kept within a line.",
                );
            }
            if arg == "--" {
                return Err("Addedami supplies the game file separator.");
            }
            if id == "retroarch" && core_switch(arg) {
                return Err("Use ‘Choose console & emulator’ to select the RetroArch core.");
            }
            needs_value = !needs_value && takes_value(id, arg);
            flags.push(arg);
        }
        if needs_value {
            return Err("Put the last switch’s value on the next line before saving.");
        }
        flags.extend_from_slice(emulator.args);
        Ok(flags)
    }
}

// Catch common dangling switches before they consume a required flag or the
// game path. Unknown and inline options remain available for other versions.
fn takes_value(id: &str, arg: &str) -> bool {
    if !arg.starts_with('-') {
        return false;
    }
    let switches = match id {
        "retroarch" => {
            "-c --config -C --connect --appendconfig --set-shader --log-file \
            --max-frames -s --save -S --savestate -r --record --recordconfig --size \
            --port --nick -d --device -U --ups --bps --ips --xdelta"
        }
        "mgba" => {
            "-C --config --scale -b --bios -l --log-level -t --savestate \
            -p --patch -s --frameskip"
        }
        "snes9x" => {
            "-conf -cartb -playbackrate -inputrate -port1 -port2 \
            -cheatcode -hdmatiming -frameskip -frametime"
        }
        "dolphin" => "-C --config -u --user -s --save_state",
        "duckstation" | "pcsx2" => "-state -statefile",
        _ => return false,
    };
    switches.split_ascii_whitespace().any(|s| {
        if id == "snes9x" {
            arg.eq_ignore_ascii_case(s)
        } else {
            arg == s
        }
    })
}

fn core_switch(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        let name = long.split('=').next().unwrap_or_default();
        return !name.is_empty() && "libretro".starts_with(name);
    }
    // Short options can be clustered or have their value attached.
    arg.strip_prefix('-')
        .is_some_and(|short| short.contains('L'))
}
