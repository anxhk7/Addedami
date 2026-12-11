use crate::{
    art, icons,
    library::{Game, Library},
    providers::{self, Lookup},
    store::Store,
};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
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
    lookup: Option<Lookup>,
    images: Images<TextureHandle>,
}

type Ticket = (usize, u64);
enum Completed {
    Local(Images<ColorImage>, Option<Lookup>),
    Remote(Result<Option<ColorImage>, String>),
}

pub struct Thumbnails {
    jobs: SyncSender<(Ticket, Game)>,
    downloads: Option<SyncSender<(Ticket, Lookup)>>,
    results: Receiver<(Ticket, Completed)>,
    cache: HashMap<usize, Slot>,
    tick: u64,
    pub error: Option<String>,
    _session: Arc<()>,
}

impl Thumbnails {
    pub fn new(ctx: Context, lib: &Library) -> Self {
        let (jobs, queue) = mpsc::sync_channel::<(Ticket, Game)>(24);
        let (sender, results) = mpsc::sync_channel(8);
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
            let (tx, rx) = mpsc::sync_channel::<(Ticket, Lookup)>(4);
            let ctx = ctx.clone();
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
                    ctx.request_repaint();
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
        thread::spawn(move || {
            let db = database.and_then(|path| Store::open(&path).ok());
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
                ctx.request_repaint();
            }
        });
        Self {
            jobs,
            downloads,
            results,
            cache: HashMap::new(),
            tick: 0,
            error: None,
            _session: session,
        }
    }

    pub fn refresh(&mut self, ctx: &Context) {
        let upload = |image| ctx.load_texture("library", image, TextureOptions::LINEAR);
        while let Ok(((index, request), result)) = self.results.try_recv() {
            // A late download must never replace newly selected art.
            let Some(slot) = self.cache.get_mut(&index).filter(|s| s.request == request) else {
                continue;
            };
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
        }
    }

    pub fn invalidate(&mut self, index: usize) {
        self.cache.remove(&index);
    }

    pub fn get(&mut self, index: usize, game: &Game) -> Option<&Images<TextureHandle>> {
        self.tick += 1;
        if !self.cache.contains_key(&index) {
            self.jobs
                .try_send(((index, self.tick), game.clone()))
                .ok()?;
            if self.cache.len() >= 128 {
                let oldest = *self.cache.iter().min_by_key(|(_, s)| s.used).unwrap().0;
                self.cache.remove(&oldest);
            }
            self.cache.insert(
                index,
                Slot {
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
            && let Some(item) = slot.lookup.take()
            && let Err(mpsc::TrySendError::Full((_, item))) =
                queue.try_send(((index, slot.request), item))
        {
            slot.lookup = Some(item);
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

    #[test]
    fn stale_result_cannot_replace_a_newly_selected_image() {
        let ctx = Context::default();
        let mut art = Thumbnails::new(ctx.clone(), &Library::default());
        let (sender, rx) = mpsc::channel();
        art.results = rx;
        art.cache.insert(
            0,
            Slot {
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
        let mut art = Thumbnails::new(ctx.clone(), &lib);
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
