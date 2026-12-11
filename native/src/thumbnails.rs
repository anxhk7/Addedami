use crate::{
    art, icons,
    library::{Game, Library},
    providers::{self, Lookup},
    store::Store,
};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
mod queue;
use queue::Queue;
use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver},
    },
    thread,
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
    lookup: Option<Lookup>,
    images: Images<TextureHandle>,
}

const TEXTURE_BUDGET: usize = 32 * 1024 * 1024;
const CACHE_LIMIT: usize = 128;
const FIRST_VIEW: usize = 15;

type Ticket = (usize, u64);
enum Completed {
    Local(Images<ColorImage>, Option<Lookup>),
    Remote(Result<Option<ColorImage>, String>),
}

pub struct Thumbnails {
    repaint: Arc<OnceLock<Context>>,
    jobs: Queue<Game>,
    downloads: Option<Queue<Lookup>>,
    results: Receiver<(Ticket, Completed)>,
    cache: HashMap<usize, Slot>,
    view: Vec<usize>,
    tick: u64,
    pub error: Option<String>,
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

    pub fn preload(lib: &Library) -> Self {
        let mut art = Self::new(lib);
        // Initial view is All games, sorted by the scanner. Only schedule local work.
        let indices: Vec<_> = lib
            .games
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.hidden)
            .take(FIRST_VIEW)
            .map(|(i, _)| i)
            .collect();
        art.set_view(&indices);
        for index in indices {
            art.get(index, &lib.games[index]);
        }
        art
    }

    pub fn new(lib: &Library) -> Self {
        let repaint = Arc::new(OnceLock::<Context>::new());
        let jobs = Queue::<Game>::new(24);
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
            let tx = Queue::<Lookup>::new(4);
            let rx = tx.worker();
            let repaint = repaint.clone();
            let sender = sender.clone();
            let legacy = covers.parent().unwrap().to_owned();
            let active = Arc::downgrade(&session);
            thread::spawn(move || {
                let mut fetch = providers::worker(dir, legacy, active.clone());
                for (ticket, lookup) in rx {
                    if active.upgrade().is_none() {
                        break;
                    }
                    let result =
                        fetch(&lookup).map(|png| png.and_then(|bytes| art::decode(&bytes)));
                    if sender.send((ticket, Completed::Remote(result))).is_err() {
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
                for (ticket, game) in queue {
                    let selected = db
                        .as_ref()
                        .and_then(|db| db.cover(&game.path))
                        .and_then(|png| art::decode(&png));
                    let chosen = selected.is_some();
                    let (mut cover, mut lookup) = if chosen {
                        (selected, None)
                    } else {
                        art::local(&game, &covers)
                    };
                    if let (Some(dir), Some(item)) = (&root, &lookup)
                        && let Some(file) = item.file(dir)
                        && let Some(image) = art::load(&file)
                    {
                        cover = Some(image);
                        lookup = None;
                    }
                    let icon = art::icon(&game, &paths[game.install], &mut saves).or_else(|| {
                        icons
                            .entry(game.install)
                            .or_insert_with(|| icons::executable(&paths[game.install]))
                            .clone()
                    });
                    let images = Images {
                        cover,
                        icon,
                        chosen,
                    };
                    if sender
                        .send((ticket, Completed::Local(images, lookup)))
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
            tick: 0,
            error: None,
            _session: session,
        }
    }

    pub fn refresh(&mut self, ctx: &Context) {
        // Register before draining results so a concurrent completion cannot miss a wakeup.
        let limit = if self.repaint.get().is_none() {
            FIRST_VIEW
        } else {
            8
        };
        self.repaint.get_or_init(|| ctx.clone());
        let upload = |image| ctx.load_texture("library", image, TextureOptions::LINEAR);
        let mut changed = false;
        // Bound uploads per frame even if workers refill the channel during refresh.
        for i in 0..limit {
            let Ok(((index, request), result)) = self.results.try_recv() else {
                break;
            };
            if i + 1 == limit {
                ctx.request_repaint();
            }
            // A late download must never replace newly selected art.
            let Some(slot) = self.cache.get_mut(&index).filter(|s| s.request == request) else {
                continue;
            };
            changed = true;
            match result {
                Completed::Local(images, lookup) => {
                    slot.images = Images {
                        cover: images.cover.map(upload),
                        icon: images.icon.map(upload),
                        chosen: images.chosen,
                    };
                    slot.lookup = lookup;
                }
                Completed::Remote(Ok(Some(image))) => slot.images.cover = Some(upload(image)),
                Completed::Remote(Err(e)) => self.error = Some(e),
                Completed::Remote(Ok(None)) => {}
            }
            slot.bytes = slot
                .images
                .cover
                .iter()
                .chain(&slot.images.icon)
                .map(TextureHandle::byte_size)
                .sum();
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
                if cache.get(&index).is_some_and(|s| s.request == request) {
                    cache.remove(&index);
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

    pub fn get(&mut self, index: usize, game: &Game) -> Option<&Images<TextureHandle>> {
        self.tick += 1;
        if !self.cache.contains_key(&index) {
            if !self.jobs.push((index, self.tick), || game.clone()) {
                return None;
            }
            self.cache.insert(
                index,
                Slot {
                    bytes: 0,
                    used: self.tick,
                    request: self.tick,
                    lookup: None,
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
        if let Some(queue) = &self.downloads
            && slot.lookup.is_some()
        {
            queue.push((index, slot.request), || slot.lookup.take().unwrap());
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

    fn slot(request: u64, bytes: usize) -> Slot {
        Slot {
            used: request,
            request,
            bytes,
            lookup: None,
            images: Images {
                cover: None,
                icon: None,
                chosen: false,
            },
        }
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
        remote.lookup = Some(Lookup {
            system: "gba",
            key: None,
            name: "test".into(),
        });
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
    fn preload_skips_hidden_games_and_stops_at_first_view() {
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
                lookup: None,
                images: Images {
                    cover: None,
                    icon: None,
                    chosen: true,
                },
            },
        );
        let image = ColorImage::filled([2, 2], Color32::BLUE);
        sender
            .send(((0, 1), Completed::Remote(Ok(Some(image)))))
            .unwrap();
        art.refresh(&ctx);
        assert!(art.cache[&0].images.cover.is_none());
        assert!(art.cache[&0].images.chosen);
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
