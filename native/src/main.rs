#![windows_subsystem = "windows"]

mod art;
mod catalog;
mod config;
mod disc;
mod epic;
mod gog;
mod icons;
mod identify;
mod instance;
mod keypad;
mod library;
mod microsoft;
mod navigation;
mod ports;
mod providers;
mod retroarch;
mod riot;
mod saves;
mod shell;
mod shortcut;
mod startup;
mod steam;
mod store;
mod thumbnails;
mod ui;
mod update;

fn main() -> eframe::Result {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-migration")) {
        if let Err(error) = ui::check_migration() {
            eprintln!("Migration check failed. {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if !instance::claim() {
        return Ok(());
    }
    let create = ui::App::prepare(|| store::Location::User.run(store::Change::Refresh, None));
    let icon = image::load_from_memory(include_bytes!("../../src/assets/icons/Addedami-DD.ico"))
        .expect("bundled icon")
        .to_rgba8();
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1180., 760.])
        .with_min_inner_size([800., 540.])
        .with_icon(eframe::egui::IconData {
            width: icon.width(),
            height: icon.height(),
            rgba: icon.into_raw(),
        });
    eframe::run_native(
        &format!("{}{}", instance::TITLE, env!("CARGO_PKG_VERSION")),
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(create(&cc.egui_ctx)))),
    )
}

#[test]
#[ignore = "reads the local Windows library"]
fn local_scan() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("native.sqlite3");
    let first = library::scan(Some(&mut store::Store::open(&path).unwrap()));
    let lib = library::scan(Some(&mut store::Store::open(&path).unwrap()));
    println!(
        "Fresh database scan {:?}, {} cached headers on second scan",
        first.elapsed, lib.reused_headers
    );
    let covers = lib
        .games
        .iter()
        .filter(|g| art::local(g, &lib.covers, None).0.is_some())
        .count();
    let emulators: Vec<_> = lib
        .installs
        .iter()
        .map(|i| icons::executable(&i.path))
        .collect();
    let mut saves = saves::Icons::default();
    let icons = lib
        .games
        .iter()
        .filter(|g| match g.install() {
            Some(i) => {
                art::icon(g, &lib.installs[i].path, &mut saves).is_some() || emulators[i].is_some()
            }
            None => match &g.runner {
                library::Runner::Store { icon, .. } => {
                    icon.as_deref().and_then(art::store_icon).is_some()
                }
                _ => g
                    .program()
                    .is_some_and(|p| icons::executable(&p.target).is_some()),
            },
        })
        .count();
    // The last row counts added programs and store games.
    let mut profiles = vec![(0, 0); lib.installs.len() + 1];
    let mut ready = 0;
    for (index, game) in lib.games.iter().enumerate() {
        let (valid, total) = &mut profiles[game.install().unwrap_or(lib.installs.len())];
        *total += 1;
        match lib.plan(index).and_then(|plan| plan.check()) {
            Ok(_) => {
                *valid += 1;
                ready += 1;
            }
            Err(problem) => println!("Launch check failed for {}. {problem}", game.name),
        }
    }
    let other = "programs and stores";
    let names = lib.installs.iter().map(|i| i.emu.name).chain([other]);
    for (name, (valid, total)) in names.zip(profiles) {
        // Emulators report even with no games, as before; the rest only when found.
        if total > 0 || name != other {
            println!("Launch checks for {name} — {valid}/{total}");
        }
    }
    println!(
        "{} emulators, {} games, {ready} launch plans, {covers} covers, {icons} icons, {} issues, scan {:?}",
        lib.installs.len(),
        lib.games.len(),
        lib.issues.len(),
        lib.elapsed
    );
    for issue in lib.issues.iter().take(4) {
        println!("{issue}");
    }
}
