#![windows_subsystem = "windows"]

mod art;
mod catalog;
mod config;
mod disc;
mod library;
mod thumbnails;
mod ui;

fn main() -> eframe::Result {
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
        Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))),
    )
}

#[test]
#[ignore = "reads the local Windows library"]
fn local_scan() {
    let lib = library::scan(Default::default());
    let covers = lib
        .games
        .iter()
        .filter(|g| art::cover(g, &lib.covers).is_some())
        .count();
    let icons = lib.games.iter().filter(|g| art::icon(g).is_some()).count();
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
