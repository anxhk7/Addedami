#![windows_subsystem = "windows"]

mod art;
mod catalog;
mod config;
mod disc;
mod icons;
mod identify;
mod library;
mod navigation;
mod providers;
mod saves;
mod store;
mod thumbnails;
mod ui;

fn main() -> eframe::Result {
    let create = ui::App::prepare(|| store::run(store::Change::Refresh, None));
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
        "Addedami  /  Rust preview",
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
        .filter(|g| art::local(g, &lib.covers).0.is_some())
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
        .filter(|g| {
            art::icon(g, &lib.installs[g.install].path, &mut saves).is_some()
                || emulators[g.install].is_some()
        })
        .count();
    let ready = (0..lib.games.len())
        .filter(|&i| lib.command(i).is_ok())
        .count();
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
