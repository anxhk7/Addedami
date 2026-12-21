use std::path::Path;

pub struct Emulator {
    pub id: &'static str,
    pub name: &'static str,
    executables: &'static str,
    pub systems: &'static [&'static str],
    pub args: &'static [&'static str],
}

const fn emulator(
    id: &'static str,
    name: &'static str,
    executables: &'static str,
    systems: &'static [&'static str],
    args: &'static [&'static str],
) -> Emulator {
    Emulator {
        id,
        name,
        executables,
        systems,
        args,
    }
}

// Order breaks ties between emulators for the same system. Match executable stems only.
#[rustfmt::skip]
pub static EMULATORS: &[Emulator] = &[
    emulator("dolphin", "Dolphin", "dolphin", &["gamecube", "wii"], &["-b", "-e"]),
    emulator("cemu", "Cemu", "cemu", &["wiiu"], &["-g"]),
    emulator("fceux", "FCEUX", "fceux fceux64", &["nes"], &[]),
    emulator("nestopia", "Nestopia UE", "nestopia", &["nes"], &[]),
    emulator("punes", "puNES", "punes punes64", &["nes"], &[]),
    emulator("snes9x", "Snes9x", "snes9x snes9x-x64", &["snes"], &[]),
    emulator("bsnes", "bsnes", "bsnes", &["snes"], &[]),
    emulator("project64", "Project64", "project64", &["n64"], &[]),
    emulator("gopher64", "gopher64", "gopher64*", &["n64"], &[]),
    emulator("rmg", "Rosalie's Mupen GUI", "rmg", &["n64"], &[]),
    emulator("mgba", "mGBA", "mgba", &["gb", "gbc", "gba"], &[]),
    emulator("sameboy", "SameBoy", "sameboy", &["gb", "gbc"], &[]),
    emulator("vbam", "VisualBoyAdvance-M", "visualboyadvance-m", &["gb", "gbc", "gba"], &[]),
    emulator("mesen", "Mesen", "mesen", &["nes", "snes", "gb", "gbc"], &[]),
    emulator("melonds", "melonDS", "melonds", &["nds"], &[]),
    emulator("azahar", "Azahar", "azahar azahar-qt", &["n3ds"], &[]),
    emulator("duckstation", "DuckStation", "duckstation-qt*", &["ps1"], &["-batch", "--"]),
    emulator("pcsx2", "PCSX2", "pcsx2 pcsx2-qt*", &["ps2"], &["-batch", "--"]),
    emulator("ppsspp", "PPSSPP", "ppssppwindows*", &["psp"], &[]),
    emulator("rpcs3", "RPCS3", "rpcs3", &["ps3"], &["--no-gui"]),
    emulator("ares", "ares", "ares", &["genesis"], &[]),
    emulator("kronos", "Kronos", "kronos", &["saturn"], &["-a", "-i"]),
    emulator("ymir", "Ymir", "ymir*", &["saturn"], &[]),
    emulator("flycast", "Flycast", "flycast", &["dreamcast"], &[]),
    emulator("redream", "Redream", "redream", &["dreamcast"], &[]),
    emulator("xemu", "xemu", "xemu", &["xbox"], &["-dvd_path"]),
    emulator("xenia", "Xenia", "xenia", &["xbox360"], &[]),
    emulator("xeniacanary", "Xenia Canary", "xenia_canary", &["xbox360"], &[]),
    emulator("stella", "Stella", "stella", &["atari2600"], &[]),
    emulator("altirra", "Altirra", "altirra altirra64 altirraarm64", &["atari5200"], &[]),
    emulator("a7800", "A7800", "a7800", &["atari7800"], &["a7800", "-cart"]),
    emulator("bigpemu", "BigPEmu", "bigpemu", &["jaguar"], &[]),
    // RetroArch's installed cores determine the systems and file formats.
    emulator("retroarch", "RetroArch", "retroarch", &[], &[]),
];

pub fn identify(path: &Path) -> Option<&'static Emulator> {
    if !path.extension()?.eq_ignore_ascii_case("exe") {
        return None;
    }
    let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
    let matched = EMULATORS.iter().find(|emu| {
        emu.executables
            .split_whitespace()
            .any(|pattern| match pattern.strip_suffix('*') {
                Some(prefix) => stem.starts_with(prefix),
                None => stem == pattern,
            })
    })?;
    // Versioned Windows builds share prefixes with installers and helpers.
    if [
        "setup",
        "installer",
        "uninstall",
        "updater",
        "crashpad",
        "crashreporter",
    ]
    .iter()
    .any(|part| stem.contains(part))
    {
        return None;
    }
    Some(matched)
}

const SYSTEMS: &[(&str, &str, &str)] = &[
    ("dolphin", "GameCube / Wii", ""),
    ("gamecube", "GameCube", "iso gcm gcz ciso rvz wia"),
    ("wii", "Wii", "iso wbfs gcz ciso rvz wia wad"),
    ("wiiu", "Wii U", "wud wux wua rpx"),
    ("ps1", "PlayStation", "cue bin img iso chd pbp"),
    ("ps2", "PlayStation 2", "iso chd cso cue"),
    ("psp", "PSP", "iso cso pbp chd"),
    ("ps3", "PlayStation 3", ""),
    ("saturn", "Saturn", "cue chd iso ccd mds"),
    ("dreamcast", "Dreamcast", "gdi cdi chd cue"),
    ("xbox", "Xbox", "iso xiso"),
    ("xbox360", "Xbox 360", "iso zar"),
    ("nes", "NES", "nes fds unf unif"),
    ("snes", "Super Nintendo", "sfc smc"),
    ("n64", "Nintendo 64", "z64 n64 v64"),
    ("gb", "Game Boy", "gb"),
    ("gbc", "Game Boy Color", "gbc"),
    ("gba", "Game Boy Advance", "gba"),
    ("nds", "Nintendo DS", "nds"),
    ("n3ds", "Nintendo 3DS", "3ds cci cxi 3dsx"),
    ("genesis", "Genesis", "md gen smd"),
    ("atari2600", "Atari 2600", "a26"),
    ("atari5200", "Atari 5200", "a52"),
    ("atari7800", "Atari 7800", "a78"),
    ("jaguar", "Atari Jaguar", "j64 jag"),
    // Added programs. No formats, so folders and file imports never claim an .exe.
    ("pc", "PC", ""),
    ("programs", "Programs", ""),
    ("steam", "Steam", ""),
    ("epic", "Epic Games", ""),
    ("gog", "GOG", ""),
    ("riot", "Riot Games", ""),
    ("microsoft", "Microsoft Store", ""),
];

/// Names the runner of added programs and store games in launch plans. Not in
/// EMULATORS, so discovery never identifies a file as it.
pub static WINDOWS: Emulator = emulator(
    "windows",
    "Windows",
    "",
    &[
        "pc",
        "programs",
        "steam",
        "epic",
        "gog",
        "riot",
        "microsoft",
    ],
    &[],
);

pub fn system_name(id: &str) -> &'static str {
    system(id).0
}

pub fn system_names() -> impl Iterator<Item = &'static str> {
    SYSTEMS.iter().map(|&(_, label, _)| label)
}

fn system(id: &str) -> (&'static str, &'static str) {
    SYSTEMS
        .iter()
        .find(|&&(system_id, _, _)| system_id == id)
        .map_or(("Other", ""), |&(_, name, formats)| (name, formats))
}

pub const DISC_SYSTEMS: &[&str] = &[
    "gamecube",
    "wii",
    "wiiu",
    "ps1",
    "ps2",
    "psp",
    "saturn",
    "dreamcast",
    "xbox",
    "xbox360",
];

pub const ARCHIVES: [&str; 2] = ["zip", "7z"];

pub fn windows_device(name: &str) -> bool {
    let device = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        device.as_str(),
        "AUX" | "CON" | "NUL" | "PRN" | "CONIN$" | "CONOUT$"
    ) || ["LPT", "COM"].iter().any(|prefix| {
        device
            .strip_prefix(prefix)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    })
}

pub fn archive(path: &Path) -> bool {
    format(path).is_some_and(|ext| ARCHIVES.iter().any(|x| ext.eq_ignore_ascii_case(x)))
}

pub fn cartridge(system: &str) -> bool {
    system != "ps3" && !DISC_SYSTEMS.contains(&system)
}

pub fn playlist(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("m3u"))
}

pub fn formats(id: &str) -> impl Iterator<Item = &'static str> {
    let formats = if id == "ps3" {
        "eboot.bin"
    } else {
        system(id).1
    };
    formats
        .split_whitespace()
        .chain(DISC_SYSTEMS.contains(&id).then_some("m3u"))
}

pub fn format(path: &Path) -> Option<&str> {
    if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("eboot.bin"))
    {
        return Some("eboot.bin");
    }
    path.extension()?.to_str()
}

pub fn accepts(id: &str, path: &Path) -> bool {
    format(path).is_some_and(|ext| formats(id).any(|s| ext.eq_ignore_ascii_case(s)))
}

pub fn title(path: &Path, saved: &str) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    if saved.is_empty()
        && (accepts("ps3", path)
            || path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("rpx")))
    {
        for dir in path.ancestors().skip(1).filter_map(Path::file_name) {
            if !["code", "ps3_game", "usrdir"]
                .iter()
                .any(|name| dir.eq_ignore_ascii_case(name))
            {
                return dir.to_string_lossy().into_owned();
            }
        }
    }
    let mut name = stem.as_ref();
    let mut disc = None;
    while name.ends_with([')', ']']) {
        let Some((before, tag)) = name.rsplit_once(['(', '[']) else {
            break;
        };
        if before.trim().is_empty() {
            break;
        }
        let label = &tag[..tag.len() - 1];
        if let Some((kind, number)) = label.split_once(' ')
            && (kind.eq_ignore_ascii_case("disc") || kind.eq_ignore_ascii_case("disk"))
            && number.starts_with(|c: char| c.is_ascii_digit())
        {
            disc = Some(label);
        }
        name = before.trim_end();
    }
    // The old app saved a file's own name, with or without its tags, as
    // the title. That was no choice of the user's, so it is tidied too.
    let saved = if saved == stem || saved == name {
        ""
    } else {
        saved
    };
    // A name the user gave stays as written; only a file's name is tidied.
    let tidied;
    if saved.is_empty() {
        tidied = tidy(name);
        name = &tidied;
    } else {
        name = saved;
    }
    if let Some(label) = disc
        && !name.to_lowercase().contains(&label.to_lowercase())
    {
        return format!("{name} ({label})");
    }
    name.to_owned()
}

/// A file name as a title: words apart and the article in front. Only the
/// name shown changes; the file and the game's identity, its path, do not.
fn tidy(stem: &str) -> String {
    let mut name = stem.to_owned();
    if !name.contains(' ') {
        if name.contains('_') {
            name = name.replace('_', " ");
        } else if name.matches('.').count() >= 2
            // "F.E.A.R" and "Dr.Mario" keep their dots; "Super.Mario.World" does not.
            && name.split('.').all(|word| word.chars().count() > 2)
        {
            name = name.replace('.', " ");
        }
    }
    let mut name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    // No-Intro names: "Legend of Zelda, The - A Link to the Past".
    let (head, tail) = match name.find(" - ") {
        Some(at) => (name[..at].to_owned(), name[at..].to_owned()),
        None => (name.clone(), String::new()),
    };
    for article in ["The", "A", "An"] {
        if let Some(rest) = head.strip_suffix(&format!(", {article}"))
            && !rest.is_empty()
        {
            name = format!("{article} {rest}{tail}");
            break;
        }
    }
    name
}
