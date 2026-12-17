use crate::{
    art, icons,
    library::{Game, Library},
    providers::{self, Failure, Lookup},
    store::Store,
};
use eframe::egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};
mod queue;
use queue::Queue;
use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

pub struct Images<T> {
    pub cover: Option<T>,
    pub icon: Option<T>,
    pub chosen: bool,
}

struct Slot {
    used: u64,
    request: u64,
    bytes: usize,
    /// Target max cover dimensions this slot was decoded for (or requested at).
    tier: [u32; 2],
    /// True while a higher-resolution decode is in flight for an already-loaded slot.
    upgrading: bool,
    lookup: Option<Request>,
    status: Status,
    images: Images<TextureHandle>,
}

struct Request {
    lookup: Lookup,
    attempts: usize,
    manual: bool,
    target: [u32; 2],
}

enum Status {
    Idle,
    Pending,
    Waiting(Instant),
    Missing,
    Failed(String),
}

impl Slot {
    fn complete(
        &mut self,
        mut job: Request,
        result: Result<Option<ColorImage>, Failure>,
        now: Instant,
        upload: impl FnOnce(ColorImage) -> TextureHandle,
    ) {
        match result {
            Ok(Some(image)) => {
                self.images.cover = Some(upload(image));
                self.status = Status::Idle;
                return;
            }
            Ok(None) => self.status = Status::Missing,
            Err(e) => {
                self.status = match [30, 120].get(job.attempts) {
                    Some(seconds) if e.retryable() => {
                        job.attempts += 1;
                        job.manual = false;
                        Status::Waiting(now + Duration::from_secs(*seconds))
                    }
                    _ => Status::Failed(e.to_string()),
                };
            }
        }
        self.lookup = Some(job);
    }
}

/// Mipmap-inclusive GPU texture budget (trilinear mipmaps add ~33% over level 0).
const TEXTURE_BUDGET: usize = 48 * 1024 * 1024;
const CACHE_LIMIT: usize = 128;
const FIRST_VIEW: usize = 15;

/// Estimated GPU memory for a mipmapped RGBA8 texture (level 0 + 1/3 mip chain).
pub(crate) fn texture_bytes(texture: &TextureHandle) -> usize {
    let base = texture.byte_size();
    base + base / 3
}

/// Choose a discrete GPU texture resolution tier for the active view and DPI scale.
/// On-disk/SQLite covers remain at `art::MAX_COVER_SIZE` (540x720) so upgrading
/// to Carousel or a higher-DPI monitor needs no network download.
pub fn target_size(carousel: bool, pixels_per_point: f32) -> [u32; 2] {
    if carousel || pixels_per_point > 1.55 {
        art::MAX_COVER_SIZE
    } else if pixels_per_point > 1.30 {
        [480, 640]
    } else if pixels_per_point > 1.05 {
        [420, 560]
    } else {
        [360, 480]
    }
}

type Ticket = (usize, u64);
struct LocalJob {
    game: Game,
    max_size: [u32; 2],
}

enum Completed {
    Local(Images<ColorImage>, Option<Lookup>, [u32; 2]),
    Remote(Request, Result<Option<ColorImage>, Failure>, [u32; 2]),
}

pub struct Thumbnails {
    repaint: Arc<OnceLock<Context>>,
    jobs: Queue<LocalJob>,
    downloads: Option<Queue<Request>>,
    results: Receiver<(Ticket, Completed)>,
    cache: HashMap<usize, Slot>,
    view: Vec<usize>,
    target: [u32; 2],
    tick: u64,
    _session: Arc<()>,
}

impl Thumbnails {
    #[cfg(test)]
    pub fn profile(&self, range: std::ops::Range<usize>) -> (bool, usize) {
        let ready = range
            .into_iter()
            .all(|i| self.cache.get(&i).is_some_and(|s| s.images.cover.is_some()));
        let bytes = self
            .cache
            .values()
            .map(|s| s.images.cover.as_ref().map_or(0, TextureHandle::byte_size))
            .sum();
        (ready, bytes)
    }

    #[cfg(test)]
    pub fn vram_bytes(&self) -> usize {
        self.cache.values().map(|s| s.bytes).sum()
    }

    pub fn preload(lib: &Library) -> Self {
        let mut art = Self::new(lib);
        let carousel =
            lib.view_layouts.get("All games") == Some(&crate::store::ViewLayout::Carousel);
        art.target = target_size(carousel, 1.0);
        // Initial view is All games. Only schedule local work.
        let mut indices: Vec<_> = lib
            .games
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.hidden && g.system != "programs" && lib.shows(g))
            .map(|(i, _)| i)
            .collect();
        lib.arrange("All games", &mut indices);
        indices.truncate(FIRST_VIEW);
        art.set_view(&indices);
        for index in indices {
            art.get(index, &lib.games[index]);
        }
        art
    }

    pub fn new(lib: &Library) -> Self {
        let repaint = Arc::new(OnceLock::<Context>::new());
        let jobs = Queue::<LocalJob>::new(24);
        let (sender, results) = mpsc::sync_channel(FIRST_VIEW);
        let session = Arc::new(());
        let covers = lib.covers.clone();
        let database = lib.database.clone();
        let root = database
            .as_deref()
            .and_then(|p| p.parent())
            .map(|p| p.to_owned());
        let downloads = if lib.downloads
            && let Some(dir) = root.clone()
        {
            let tx = Queue::<Request>::new(4);
            let rx = tx.worker();
            let repaint = repaint.clone();
            let sender = sender.clone();
            let legacy = covers.parent().unwrap().to_owned();
            let active = Arc::downgrade(&session);
            thread::spawn(move || {
                let mut fetch = providers::worker(dir, legacy, active.clone());
                for (ticket, job) in rx {
                    if active.upgrade().is_none() {
                        break;
                    }
                    let target = job.target;
                    let result = fetch(&job.lookup, job.manual)
                        .map(|png| png.and_then(|bytes| art::decode_bounded(&bytes, target)));
                    if sender
                        .send((ticket, Completed::Remote(job, result, target)))
                        .is_err()
                    {
                        break;
                    }
                    if let Some(ctx) = repaint.get() {
                        ctx.request_repaint();
                    }
                }
            });
            Some(tx)
        } else {
            None
        };
        let paths: Vec<_> = lib
            .installs
            .iter()
            .map(|install| install.path.clone())
            .collect();
        let workers =
            thread::available_parallelism().map_or(1, |n| if n.get() >= 4 { 2 } else { 1 });
        for _ in 0..workers {
            let queue = jobs.worker();
            let (database, paths, root, covers) = (
                database.clone(),
                paths.clone(),
                root.clone(),
                covers.clone(),
            );
            let (sender, repaint) = (sender.clone(), repaint.clone());
            thread::spawn(move || {
                let db = database.and_then(|path| Store::reader(&path).ok());
                let mut icons = HashMap::new();
                let mut saves = crate::saves::Icons::default();
                for (ticket, LocalJob { game, max_size }) in queue {
                    let selected = db
                        .as_ref()
                        .and_then(|db| db.cover(&game.saved_as()))
                        .and_then(|png| art::decode_bounded(&png, max_size));
                    let chosen = selected.is_some();
                    let (cover, lookup) = if chosen {
                        (selected, None)
                    } else {
                        art::local_sized(&game, &covers, root.as_deref(), max_size)
                    };
                    let icon = match game.install() {
                        Some(install) => {
                            art::icon(&game, &paths[install], &mut saves).or_else(|| {
                                icons
                                    .entry(install)
                                    .or_insert_with(|| icons::executable(&paths[install]))
                                    .clone()
                            })
                        }
                        None => match &game.runner {
                            crate::library::Runner::Store { icon, .. } => {
                                icon.as_deref().and_then(art::store_icon)
                            }
                            _ => game.program().and_then(|p| icons::executable(&p.target)),
                        },
                    };
                    let images = Images {
                        cover,
                        icon,
                        chosen,
                    };
                    if sender
                        .send((ticket, Completed::Local(images, lookup, max_size)))
                        .is_err()
                    {
                        break;
                    }
                    if let Some(ctx) = repaint.get() {
                        ctx.request_repaint();
                    }
                }
            });
        }
        Self {
            repaint,
            jobs,
            downloads,
            results,
            cache: HashMap::new(),
            view: Vec::new(),
            target: art::MAX_COVER_SIZE,
            tick: 0,
            _session: session,
        }
    }

    pub fn set_target(&mut self, max_size: [u32; 2]) {
        self.target = max_size;
    }

    pub fn refresh(&mut self, ctx: &Context) {
        // Register before draining results so a concurrent completion cannot miss a wakeup.
        let limit = if self.repaint.get().is_none() {
            FIRST_VIEW
        } else {
            8
        };
        self.repaint.get_or_init(|| ctx.clone());
        let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
        let upload = |image| ctx.load_texture("library", image, options);
        let mut changed = false;
        let mut uploaded = 0;
        // Bound GPU uploads per frame while discarding stale scrolled-away results immediately.
        while uploaded < limit {
            let Ok(((index, request), result)) = self.results.try_recv() else {
                break;
            };
            // A late download must never replace newly selected art.
            let Some(slot) = self.cache.get_mut(&index).filter(|s| s.request == request) else {
                continue;
            };
            changed = true;
            uploaded += 1;
            match result {
                Completed::Local(images, lookup, tier) => {
                    slot.images = Images {
                        cover: images.cover.map(upload),
                        icon: images.icon.map(upload),
                        chosen: images.chosen,
                    };
                    slot.tier = tier;
                    slot.upgrading = false;
                    if let Some(lookup) = lookup
                        && self.downloads.is_some()
                    {
                        slot.lookup = Some(Request {
                            lookup,
                            attempts: 0,
                            manual: false,
                            target: self.target,
                        });
                        slot.status = Status::Pending;
                    }
                }
                Completed::Remote(job, result, tier) => {
                    slot.complete(job, result, Instant::now(), upload);
                    if slot.images.cover.is_some() {
                        slot.tier = tier;
                    }
                }
            }
            slot.bytes = slot
                .images
                .cover
                .iter()
                .chain(&slot.images.icon)
                .map(texture_bytes)
                .sum();
            if uploaded == limit {
                ctx.request_repaint();
            }
        }
        if changed {
            self.trim();
        }
    }

    pub fn set_view(&mut self, indices: &[usize]) {
        if indices == self.view {
            return;
        }
        self.view.clear();
        self.view.extend_from_slice(indices);
        let cache = &mut self.cache;
        self.jobs.prune(
            |(index, _)| indices.contains(&index),
            |(index, request), _| {
                if let Some(slot) = cache.get_mut(&index).filter(|s| s.request == request) {
                    if slot.upgrading {
                        slot.upgrading = false;
                    } else {
                        cache.remove(&index);
                    }
                }
            },
        );
        if let Some(queue) = &self.downloads {
            queue.prune(
                |(index, _)| indices.contains(&index),
                |(index, request), lookup| {
                    if let Some(slot) = cache.get_mut(&index).filter(|s| s.request == request) {
                        slot.lookup = Some(lookup);
                    }
                },
            );
        }
        self.trim();
    }

    // Keep the current viewport resident even on an unusually large display.
    fn trim(&mut self) {
        let mut bytes: usize = self.cache.values().map(|s| s.bytes).sum();
        while self.cache.len() > CACHE_LIMIT || bytes > TEXTURE_BUDGET {
            let Some((&oldest, _)) = self
                .cache
                .iter()
                .filter(|(i, _)| !self.view.contains(i))
                .min_by_key(|(_, slot)| slot.used)
            else {
                break;
            };
            bytes -= self.cache.remove(&oldest).unwrap().bytes;
        }
    }

    pub fn invalidate(&mut self, index: usize) {
        self.cache.remove(&index);
    }

    pub fn problem(&self, index: usize) -> Option<&str> {
        match &self.cache.get(&index)?.status {
            Status::Waiting(_) => Some("Cover unavailable. Addedami will retry automatically."),
            Status::Missing => Some("No matching cover found."),
            Status::Failed(message) => Some(message),
            _ => None,
        }
    }

    pub fn retry(&mut self, index: usize) {
        if self.problem(index).is_some()
            && let Some(slot) = self.cache.get_mut(&index)
            && let Some(job) = &mut slot.lookup
        {
            job.attempts = 0;
            job.manual = true;
            slot.status = Status::Pending;
        }
    }

    pub fn missing_in_view(&self) -> impl Iterator<Item = usize> + '_ {
        self.view
            .iter()
            .copied()
            .filter(|&i| self.problem(i).is_some())
    }

    pub fn retry_visible(&mut self) {
        for i in self.missing_in_view().collect::<Vec<_>>() {
            self.retry(i);
        }
    }

    pub fn get(&mut self, index: usize, game: &Game) -> Option<&Images<TextureHandle>> {
        self.tick += 1;
        let target = self.target;
        if !self.cache.contains_key(&index) {
            if !self.jobs.push((index, self.tick), || LocalJob {
                game: game.clone(),
                max_size: target,
            }) {
                return None;
            }
            self.cache.insert(
                index,
                Slot {
                    bytes: 0,
                    used: self.tick,
                    request: self.tick,
                    tier: target,
                    upgrading: false,
                    lookup: None,
                    status: Status::Idle,
                    images: Images {
                        cover: None,
                        icon: None,
                        chosen: false,
                    },
                },
            );
        }
        let slot = self.cache.get_mut(&index)?;
        slot.used = self.tick;
        // Seamlessly upgrade an existing lower-tier cover when entering Carousel
        // or moving to a higher-DPI monitor, keeping the current texture visible.
        // Skip re-decoding covers that were already smaller than their previous cap.
        let capped = slot.images.cover.as_ref().is_some_and(|tex| {
            let [w, h] = tex.size();
            (w as u32) >= slot.tier[0].saturating_sub(1)
                || (h as u32) >= slot.tier[1].saturating_sub(1)
        });
        if !slot.upgrading
            && capped
            && (slot.tier[0] < target[0] || slot.tier[1] < target[1])
            && self.jobs.push((index, self.tick), || LocalJob {
                game: game.clone(),
                max_size: target,
            })
        {
            slot.request = self.tick;
            slot.upgrading = true;
        }
        // Only cards requested by the grid can wake up and retry. A dropped
        // or scrolled-away card never holds the network worker asleep.
        if let Status::Waiting(at) = slot.status {
            let delay = at.saturating_duration_since(Instant::now());
            if delay.is_zero() {
                slot.status = Status::Pending;
            } else if let Some(ctx) = self.repaint.get() {
                ctx.request_repaint_after(delay);
            }
        }
        if let Some(queue) = &self.downloads
            && matches!(slot.status, Status::Pending)
            && slot.lookup.is_some()
        {
            queue.push((index, slot.request), || {
                let mut req = slot.lookup.take().unwrap();
                req.target = target;
                req
            });
        }
        Some(&slot.images)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use eframe::egui::Color32;
    use std::time::{Duration, Instant};

    fn request() -> Request {
        Request {
            lookup: Lookup {
                system: "gba",
                key: None,
                name: "test".into(),
                url: None,
            },
            attempts: 0,
            manual: false,
            target: art::MAX_COVER_SIZE,
        }
    }

    fn slot(request: u64, bytes: usize) -> Slot {
        Slot {
            used: request,
            request,
            bytes,
            tier: art::MAX_COVER_SIZE,
            upgrading: false,
            lookup: None,
            status: Status::Idle,
            images: Images {
                cover: None,
                icon: None,
                chosen: false,
            },
        }
    }

    #[test]
    fn automatic_retries_are_bounded_and_only_due_jobs_reenter_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("roms")).unwrap();
        std::fs::write(root.join("mGBA.exe"), []).unwrap();
        std::fs::write(root.join("roms/test.gba"), []).unwrap();
        let lib = crate::library::collect(root, None, vec![], vec![root.into()]);
        let mut art = Thumbnails::new(&lib);
        art.downloads = Some(Queue::new(1));
        art.set_view(&[0]);
        art.cache.insert(0, slot(1, 0));
        let mut job = request();
        for seconds in [30, 120] {
            let now = Instant::now();
            let card = art.cache.get_mut(&0).unwrap();
            card.complete(job, Err(Failure::Timeout), now, |_| unreachable!());
            assert!(
                matches!(card.status, Status::Waiting(at) if at == now + Duration::from_secs(seconds))
            );
            art.get(0, &lib.games[0]);
            let card = art.cache.get_mut(&0).unwrap();
            assert!(card.lookup.is_some());
            card.status = Status::Waiting(now);
            art.get(0, &lib.games[0]);
            assert!(art.cache[&0].lookup.is_none());
            let mut worker = art.downloads.as_ref().unwrap().worker();
            job = worker.next().unwrap().1;
            assert!(!job.manual);
        }
        art.cache.get_mut(&0).unwrap().complete(
            job,
            Err(Failure::Timeout),
            Instant::now(),
            |_| unreachable!(),
        );
        art.get(0, &lib.games[0]);
        assert!(matches!(art.cache[&0].status, Status::Failed(_)));
        assert!(art.cache[&0].lookup.is_some());
        art.retry_visible();
        assert!(art.cache[&0].lookup.as_ref().unwrap().manual);
        assert!(art.problem(0).is_none());
    }

    #[test]
    fn manual_retry_preserves_hidden_and_completed_cards() {
        let mut art = Thumbnails::new(&Library::default());
        for (i, result) in [
            Ok(None),
            Err(Failure::Permanent("Unavailable".into())),
            Ok(None),
        ]
        .into_iter()
        .enumerate()
        {
            let mut card = slot(i as u64, 0);
            card.complete(request(), result, Instant::now(), |_| unreachable!());
            art.cache.insert(i, card);
        }
        art.cache.insert(3, slot(3, 0));
        art.set_view(&[0, 1, 3]);
        assert_eq!(art.missing_in_view().count(), 2);
        art.retry_visible();
        assert_eq!(art.missing_in_view().count(), 0);
        assert!(matches!(art.cache[&2].status, Status::Missing));
        assert!(matches!(art.cache[&3].status, Status::Idle));
    }

    #[test]
    fn scrolling_releases_pending_work_and_preserves_download_retries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("roms")).unwrap();
        std::fs::write(root.join("mGBA.exe"), []).unwrap();
        std::fs::write(root.join("roms/test.gba"), []).unwrap();
        let lib = crate::library::collect(root, None, vec![], vec![root.into()]);
        let mut art = Thumbnails::new(&lib);
        // No consumers, so queued work cannot race the viewport change.
        art.jobs = Queue::new(2);
        art.downloads = Some(Queue::new(1));
        art.set_view(&[0, 1, 2]);
        let game = &lib.games[0];
        assert!(art.get(0, game).is_some());
        assert!(art.get(1, game).is_some());
        assert!(art.get(3, game).is_none());
        let mut remote = slot(5, 0);
        remote.lookup = Some(request());
        remote.status = Status::Pending;
        art.cache.insert(2, remote);
        art.get(2, game);
        assert!(art.cache[&2].lookup.is_none());
        art.set_view(&[1, 3]);
        assert!(!art.cache.contains_key(&0));
        assert!(art.cache[&2].lookup.is_some());
        assert!(art.get(3, game).is_some());
        let mut worker = art.jobs.worker();
        assert_eq!(worker.next().unwrap().0.0, 1);
        assert_eq!(worker.next().unwrap().0.0, 3);
        art.set_view(&[2]);
        art.get(2, game);
        assert!(art.cache[&2].lookup.is_none());
        drop(art);
        assert!(worker.next().is_none());
    }

    #[test]
    fn texture_budget_protects_view_and_evicts_least_recent_first() {
        let mut art = Thumbnails::new(&Library::default());
        for i in 0..3 {
            art.cache.insert(i, slot(i as u64, TEXTURE_BUDGET / 2));
        }
        art.set_view(&[0]);
        assert!(art.cache.contains_key(&0) && art.cache.contains_key(&2));
        assert!(!art.cache.contains_key(&1));
        art.cache.insert(3, slot(3, TEXTURE_BUDGET));
        art.set_view(&[0, 3]);
        assert_eq!(art.cache.len(), 2);
        art.set_view(&[]);
        assert_eq!(art.cache.len(), 1);
        assert!(art.cache.contains_key(&3));
        for i in 4..200 {
            art.cache.insert(i, slot(i as u64, 0));
        }
        art.trim();
        assert_eq!(art.cache.len(), CACHE_LIMIT);
        assert!(art.cache.contains_key(&199));
    }

    #[test]
    fn preload_skips_cards_outside_all_games_and_stops_at_first_view() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("roms")).unwrap();
        std::fs::write(root.join("mGBA.exe"), []).unwrap();
        for i in 0..FIRST_VIEW + 2 {
            std::fs::write(root.join(format!("roms/test{i}.gba")), []).unwrap();
        }
        let mut lib = crate::library::collect(root, None, vec![], vec![root.into()]);
        lib.games[0].hidden = true;
        let art = Thumbnails::preload(&lib);
        assert_eq!(art.view, (1..=FIRST_VIEW).collect::<Vec<_>>());
        assert_eq!(art.cache.len(), FIRST_VIEW);
        lib.games[1].system = "programs";
        let art = Thumbnails::preload(&lib);
        assert_eq!(art.view, (2..FIRST_VIEW + 2).collect::<Vec<_>>());
        // By source, the last card's console comes first.
        lib.games[FIRST_VIEW + 1].system = "atari2600";
        let source = crate::store::ViewSort::Source;
        lib.view_sorts.insert("All games".into(), source);
        let art = Thumbnails::preload(&lib);
        let mut first = vec![FIRST_VIEW + 1];
        first.extend(2..=FIRST_VIEW);
        assert_eq!(art.view, first);
        lib.off.insert("emulators");
        assert!(Thumbnails::preload(&lib).view.is_empty());
    }

    #[test]
    fn stale_result_cannot_replace_a_newly_selected_image() {
        let ctx = Context::default();
        let mut art = Thumbnails::new(&Library::default());
        let (sender, rx) = mpsc::channel();
        art.results = rx;
        art.cache.insert(
            0,
            Slot {
                bytes: 0,
                used: 2,
                request: 2,
                tier: art::MAX_COVER_SIZE,
                upgrading: false,
                lookup: None,
                status: Status::Idle,
                images: Images {
                    cover: None,
                    icon: None,
                    chosen: true,
                },
            },
        );
        let image = ColorImage::filled([2, 2], Color32::BLUE);
        sender
            .send((
                (0, 1),
                Completed::Remote(request(), Ok(Some(image)), art::MAX_COVER_SIZE),
            ))
            .unwrap();
        art.refresh(&ctx);
        assert!(art.cache[&0].images.cover.is_none());
        assert!(art.cache[&0].images.chosen);
    }

    #[test]
    fn resolution_tiers_and_mipmap_accounting_match_display_scaling() {
        assert_eq!(target_size(false, 1.0), [360, 480]);
        assert_eq!(target_size(false, 1.25), [420, 560]);
        assert_eq!(target_size(false, 1.5), [480, 640]);
        assert_eq!(target_size(false, 1.75), [540, 720]);
        assert_eq!(target_size(false, 2.0), [540, 720]);
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            assert_eq!(target_size(true, scale), [540, 720]);
        }

        let ctx = Context::default();
        let tex = ctx.load_texture(
            "test",
            ColorImage::filled([360, 480], Color32::WHITE),
            TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
        );
        let level0 = 360 * 480 * 4;
        assert_eq!(tex.byte_size(), level0);
        assert_eq!(texture_bytes(&tex), level0 + level0 / 3);
    }

    #[test]
    fn higher_resolution_tier_upgrades_in_place_without_blanking_or_downgrading() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("roms")).unwrap();
        std::fs::write(root.join("mGBA.exe"), []).unwrap();
        let rom = root.join("roms/HiRes.gba");
        std::fs::write(&rom, []).unwrap();
        let cover = image::RgbImage::from_pixel(900, 1200, image::Rgb([30, 80, 140]));
        cover.save(rom.with_extension("png")).unwrap();
        let mut lib = crate::library::collect(root, None, vec![], vec![root.into()]);
        lib.downloads = false;

        let ctx = Context::default();
        let mut art = Thumbnails::new(&lib);
        art.set_target(target_size(false, 1.0));
        art.set_view(&[0]);
        let wait_size = |art: &mut Thumbnails, expected: [usize; 2]| {
            let start = Instant::now();
            loop {
                art.refresh(&ctx);
                if let Some(images) = art.get(0, &lib.games[0])
                    && let Some(tex) = &images.cover
                    && tex.size() == expected
                {
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(5));
            }
        };
        wait_size(&mut art, [360, 480]);

        // Raising tier (e.g. entering Carousel or moving to 200% DPI) keeps the cover visible while upgrading.
        art.set_target(target_size(true, 1.0));
        assert!(art.get(0, &lib.games[0]).unwrap().cover.is_some());
        wait_size(&mut art, [540, 720]);

        // Lowering tier never downgrades an already resident higher-res cover.
        art.set_target(target_size(false, 1.0));
        assert_eq!(
            art.get(0, &lib.games[0])
                .unwrap()
                .cover
                .as_ref()
                .unwrap()
                .size(),
            [540, 720]
        );
    }

    #[test]
    fn offline_mode_reuses_downloads_and_custom_images_take_priority() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("roms")).unwrap();
        let path = root.join("roms/test.gba");
        let mut bytes = [0u8; 176];
        bytes[172..].copy_from_slice(b"TEST");
        std::fs::write(&path, bytes).unwrap();
        std::fs::write(root.join("mGBA.exe"), []).unwrap();
        let mut db = Store::open(&root.join("test.sqlite3")).unwrap();
        db.change(crate::store::Change::Downloads(false)).unwrap();
        let lib = crate::library::collect(root, Some(&mut db), vec![], vec![root.to_owned()]);
        let downloaded = root.join("covers/gba-TEST.png");
        std::fs::create_dir(root.join("covers")).unwrap();
        std::fs::write(
            &downloaded,
            include_bytes!("../../src/assets/branding/Addedami-Pearl.png"),
        )
        .unwrap();
        let ctx = Context::default();
        let mut art = Thumbnails::new(&lib);
        assert!(art.downloads.is_none());
        for custom in [false, true, false] {
            db.set_cover(&path, custom.then_some(downloaded.as_path()))
                .unwrap();
            art.invalidate(0);
            let start = Instant::now();
            loop {
                art.refresh(&ctx);
                if let Some(images) = art.get(0, &lib.games[0])
                    && images.cover.is_some()
                {
                    assert_eq!(images.chosen, custom);
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}
