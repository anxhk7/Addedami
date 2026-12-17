//! Opt-in Windows benchmark. Each pass gets a new process and graphics context.
use super::*;
use crate::store::Store;
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{
    ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
    Threading::GetCurrentProcess,
};
use winit::platform::windows::EventLoopBuilderExtWindows;

const GAMES: usize = 10_000;
const STEPS: usize = 120;
const CHILD: &str = "ADDEDAMI_PROFILE_LIBRARY_CHILD";
const CAROUSEL: &str = "ADDEDAMI_PROFILE_CAROUSEL";

#[test]
#[ignore = "opens two temporary Windows previews with synthetic games and covers"]
fn profile_library() {
    run_profile(false, "ui::profile::profile_library");
}

#[test]
#[ignore = "opens two temporary Windows carousel previews with synthetic games and covers"]
fn profile_carousel() {
    run_profile(true, "ui::profile::profile_carousel");
}

fn run_profile(carousel: bool, test_name: &str) {
    if std::env::var_os(CHILD).is_some() {
        run_window(std::env::var_os(CAROUSEL).is_some());
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let roms = root.path().join("roms");
    fs::create_dir(&roms).unwrap();
    fs::write(root.path().join("mGBA.exe"), []).unwrap();
    let mut jpeg = Vec::new();
    let pixels = image::RgbImage::from_fn(960, 1320, |x, y| {
        image::Rgb([x as u8, y as u8, ((x ^ y) / 4) as u8])
    });
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode_image(&pixels)
        .unwrap();
    for i in 0..GAMES {
        let path = roms.join(format!("Game {i:05}.gba"));
        fs::write(&path, []).unwrap();
        if !(650..GAMES - 30).contains(&i) {
            fs::write(path.with_extension("jpg"), &jpeg).unwrap();
        }
    }
    for pass in ["fresh", "repeat"] {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", test_name, "--ignored", "--nocapture"])
            .current_dir(root.path())
            .env(CHILD, pass);
        if carousel {
            command.env(CAROUSEL, "1");
        }
        let status = command.status().unwrap();
        assert!(status.success());
    }
}

struct Profile {
    app: App,
    carousel: bool,
    start: Instant,
    grid: Option<Duration>,
    ready: Option<Duration>,
    last: Instant,
    jump: Option<Instant>,
    intervals: Vec<Duration>,
    draws: Vec<Duration>,
    done: bool,
}

fn run_window(carousel: bool) {
    let root = std::env::current_dir().unwrap();
    assert!(root.join("roms/Game 09999.gba").is_file());
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180., 760.])
            .with_resizable(false),
        event_loop_builder: Some(Box::new(|builder| {
            builder.with_any_thread(true);
        })),
        ..Default::default()
    };
    let start = Instant::now();
    let create = App::prepare(move || {
        let mut db = Store::open(&root.join("profile.sqlite3")).unwrap();
        if carousel {
            db.save_view_layout("All games", crate::store::ViewLayout::Carousel)
                .unwrap();
        }
        let mut lib = library::collect(&root, Some(&mut db), vec![root.join("mGBA.exe")], vec![]);
        lib.downloads = false;
        Ok(Update::Scanned(Box::new(lib)))
    });
    eframe::run_native(
        "Addedami performance test",
        options,
        Box::new(move |cc| {
            let app = create(&cc.egui_ctx);
            Ok(Box::new(Profile {
                app,
                carousel,
                start,
                grid: None,
                ready: None,
                last: start,
                jump: None,
                intervals: Vec::new(),
                draws: Vec::new(),
                done: false,
            }))
        }),
    )
    .unwrap();
}

fn p95(values: &mut [Duration]) -> Duration {
    values.sort_unstable();
    values[values.len() * 95 / 100]
}

impl eframe::App for Profile {
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        raw.events.clear();
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.done {
            return;
        }
        assert!(
            self.start.elapsed() < Duration::from_secs(30),
            "profile timed out"
        );
        let frame = Instant::now();
        let moving = self.ready.is_some() && self.draws.len() < STEPS;
        if moving {
            self.app.cursor.grid();
            self.app.cursor.pos = (self.draws.len() + 1) * 5;
        } else if self.ready.is_some() && self.jump.is_none() {
            self.app.cursor.grid();
            self.app.cursor.pos = GAMES - 1;
            self.jump = Some(frame);
        }
        self.app.draw(ctx);
        ctx.request_repaint();
        let Some(art) = &self.app.art else { return };
        assert_eq!(self.app.visible.len(), GAMES);
        self.grid.get_or_insert_with(|| self.start.elapsed());
        let cover_window = if self.carousel { 5 } else { 15 };
        let Some(ready) = self.ready else {
            if art.profile(0..cover_window).0 {
                self.ready = Some(self.start.elapsed());
            }
            self.last = frame;
            return;
        };
        if moving {
            self.draws.push(frame.elapsed());
            self.intervals.push(frame - self.last);
        } else if let Some(jump) = self.jump
            && let (true, bytes) = art.profile(GAMES - cover_window..GAMES)
        {
            let mut mem = PROCESS_MEMORY_COUNTERS::default();
            let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            // SAFETY: this process owns the handle and the output buffer has the requested size.
            assert_ne!(
                unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut mem, size) },
                0
            );
            let mib = |n: usize| n as f64 / 1048576.;
            println!(
                "{}: grid {:.1?}, first 15 covers {:.1?}, jump {:.1?}, p95 draw {:.2?}, p95 frame interval {:.2?}, covers {:.1} MiB (est. VRAM {:.1} MiB), working set {:.1} MiB, peak working set {:.1} MiB",
                std::env::var(CHILD).unwrap(),
                self.grid.unwrap(),
                ready,
                jump.elapsed(),
                p95(&mut self.draws),
                p95(&mut self.intervals),
                mib(bytes),
                mib(art.vram_bytes()),
                mib(mem.WorkingSetSize),
                mib(mem.PeakWorkingSetSize)
            );
            self.done = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.last = frame;
    }
}
