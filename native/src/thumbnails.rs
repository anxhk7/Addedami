use crate::{art, library::Game};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};

#[derive(Default)]
pub struct Images<T> {
    pub cover: Option<T>,
    pub icon: Option<T>,
}

struct Slot {
    used: u64,
    images: Images<TextureHandle>,
}

pub struct Thumbnails {
    jobs: SyncSender<(usize, Game)>,
    results: Receiver<(usize, Images<ColorImage>)>,
    cache: HashMap<usize, Slot>,
    tick: u64,
}

impl Thumbnails {
    pub fn new(ctx: Context, covers: PathBuf) -> Self {
        let (jobs, queue) = mpsc::sync_channel::<(usize, Game)>(24);
        let (sender, results) = mpsc::sync_channel(8);
        thread::spawn(move || {
            for (index, game) in queue {
                let images = Images {
                    cover: art::cover(&game, &covers),
                    icon: art::icon(&game),
                };
                if sender.send((index, images)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            jobs,
            results,
            cache: HashMap::new(),
            tick: 0,
        }
    }

    pub fn refresh(&mut self, ctx: &Context) {
        let upload = |image| ctx.load_texture("library", image, TextureOptions::LINEAR);
        while let Ok((index, images)) = self.results.try_recv() {
            if let Some(slot) = self.cache.get_mut(&index) {
                slot.images = Images {
                    cover: images.cover.map(upload),
                    icon: images.icon.map(upload),
                };
            }
        }
    }

    pub fn get(&mut self, index: usize, game: &Game) -> Option<&Images<TextureHandle>> {
        self.tick += 1;
        if !self.cache.contains_key(&index) {
            self.jobs.try_send((index, game.clone())).ok()?;
            if self.cache.len() >= 128 {
                let oldest = *self.cache.iter().min_by_key(|(_, s)| s.used).unwrap().0;
                self.cache.remove(&oldest);
            }
            self.cache.insert(
                index,
                Slot {
                    used: self.tick,
                    images: Images {
                        cover: None,
                        icon: None,
                    },
                },
            );
        }
        let slot = self.cache.get_mut(&index)?;
        slot.used = self.tick;
        Some(&slot.images)
    }
}
