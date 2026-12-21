//! Modal picker showing downloaded cover candidates and a local file fallback.
use super::*;
use crate::{art, providers};
use std::path::Path;

const PICKER_WIDTH: f32 = 540.;
const THUMB_SIZE: Vec2 = vec2(120., 180.);
const THUMB_GAP: f32 = 12.;
const THUMB_DECODE: [u32; 2] = [240, 360];

type CoverBatch = Result<Vec<(Vec<u8>, ColorImage)>, String>;

struct CoverChoice {
    png: Vec<u8>,
    texture: TextureHandle,
}

pub(super) struct CoverPicker {
    index: usize,
    saved_as: PathBuf,
    name: String,
    lookup: Option<providers::Lookup>,
    roots: Option<(PathBuf, PathBuf)>,
    pending: Option<Receiver<CoverBatch>>,
    covers: Vec<CoverChoice>,
    error: Option<String>,
}

impl CoverPicker {
    #[cfg(test)]
    pub(super) fn with_receiver(
        index: usize,
        saved_as: PathBuf,
        name: String,
        rx: Receiver<CoverBatch>,
    ) -> Self {
        Self {
            index,
            saved_as,
            name,
            lookup: None,
            roots: None,
            pending: Some(rx),
            covers: Vec::new(),
            error: None,
        }
    }

    fn start(&mut self, ctx: &Context) {
        self.covers.clear();
        self.error = None;
        let (Some(lookup), Some((root, legacy))) = (self.lookup.clone(), self.roots.clone()) else {
            self.pending = None;
            return;
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = providers::candidates(root, legacy, &lookup)
                .map(|items| {
                    items
                        .into_iter()
                        .filter_map(|png| {
                            let image = art::decode_bounded(&png, THUMB_DECODE)?;
                            Some((png, image))
                        })
                        .collect()
                })
                .map_err(|err| err.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(rx);
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.pending else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(items)) => {
                self.pending = None;
                let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
                self.covers = items
                    .into_iter()
                    .enumerate()
                    .map(|(i, (png, image))| CoverChoice {
                        png,
                        texture: ctx.load_texture(format!("cover choice {i}"), image, options),
                    })
                    .collect();
            }
            Ok(Err(err)) => {
                self.pending = None;
                self.error = Some(err);
            }
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.error = Some("Cover search stopped unexpectedly.".into());
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

impl App {
    pub(super) fn open_cover_picker(&mut self, ctx: &Context, index: usize) {
        let Some(game) = self.lib.games.get(index) else {
            return;
        };
        let root = self
            .lib
            .database
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned)
            .or_else(|| self.location.root());
        let legacy = self
            .lib
            .covers
            .parent()
            .map(Path::to_owned)
            .unwrap_or_else(|| self.lib.covers.clone());
        let lookup = art::lookup(game);
        let mut picker = CoverPicker {
            index,
            saved_as: game.saved_as(),
            name: game.name.clone(),
            lookup,
            roots: root.map(|dir| (dir, legacy)),
            pending: None,
            covers: Vec::new(),
            error: None,
        };
        picker.start(ctx);
        self.cover_picker = Some(picker);
    }

    pub(super) fn cover_picker_window(&mut self, ctx: &Context) {
        let Some(picker) = &mut self.cover_picker else {
            return;
        };
        picker.poll(ctx);
        let body_height = (ctx.content_rect().height() - 210.).clamp(200., 380.);
        let mut picked = None;
        let mut file = None;
        let mut retry = false;
        let mut cancel = false;
        let modal = theme::dialog(ctx, "choose cover", |ui| {
            ui.set_width(PICKER_WIDTH);
            ui.set_max_width(PICKER_WIDTH);
            ui.heading("Choose cover");
            ui.add(
                Label::new(
                    RichText::new(&picker.name)
                        .font(theme::semibold(15.))
                        .color(colors().glow),
                )
                .truncate(),
            )
            .on_hover_text(&picker.name);
            ui.add_space(4.);
            // Fixed body box prevents any size jump between loading, results and empty states.
            ui.allocate_ui_with_layout(
                vec2(PICKER_WIDTH, body_height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_min_size(vec2(PICKER_WIDTH, body_height));
                    ui.set_max_size(vec2(PICKER_WIDTH, body_height));
                    if picker.pending.is_some() {
                        ui.add_space((body_height - 48.).max(0.) * 0.45);
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.add_space(6.);
                            ui.colored_label(colors().muted, "Looking for covers…");
                        });
                    } else if let Some(err) = &picker.error {
                        ui.add_space((body_height - 72.).max(0.) * 0.45);
                        ui.vertical_centered(|ui| {
                            ui.colored_label(colors().warning, err);
                            ui.add_space(8.);
                            if ui.button("Retry").clicked() {
                                retry = true;
                            }
                        });
                    } else if picker.covers.is_empty() {
                        ui.add_space((body_height - 24.).max(0.) * 0.45);
                        ui.vertical_centered(|ui| {
                            ui.colored_label(
                                colors().muted,
                                "No covers found online for this game.",
                            );
                        });
                    } else {
                        ScrollArea::vertical()
                            .id_salt("cover choices")
                            .auto_shrink([false, false])
                            .max_height(body_height)
                            .show(ui, |ui| {
                                let cols = 4usize;
                                let inner_w = PICKER_WIDTH - theme::SCROLL_GUTTER;
                                let c = colors();
                                for (row_index, row) in picker.covers.chunks(cols).enumerate() {
                                    let (_, rect) = ui.allocate_space(vec2(inner_w, THUMB_SIZE.y));
                                    for (col, choice) in row.iter().enumerate() {
                                        let i = row_index * cols + col;
                                        let cell = Rect::from_min_size(
                                            rect.min
                                                + vec2(col as f32 * (THUMB_SIZE.x + THUMB_GAP), 0.),
                                            THUMB_SIZE,
                                        );
                                        let response = ui
                                            .interact(
                                                cell,
                                                ui.id().with(("cover choice", i)),
                                                Sense::click(),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand);
                                        response.widget_info(|| {
                                            WidgetInfo::labeled(
                                                WidgetType::Button,
                                                true,
                                                format!("Cover option {}", i + 1),
                                            )
                                        });
                                        let p = ui.painter();
                                        let hovered = response.hovered() || response.has_focus();
                                        p.rect(
                                            cell,
                                            7,
                                            c.surface_deep,
                                            Stroke::new(
                                                if hovered { 2.0_f32 } else { 1.0_f32 },
                                                if hovered {
                                                    c.glow
                                                } else {
                                                    c.outline.gamma_multiply(0.75)
                                                },
                                            ),
                                            StrokeKind::Inside,
                                        );
                                        let inner = cell.shrink(4.);
                                        let natural = choice.texture.size_vec2();
                                        let fit = (inner.size() / natural).min_elem();
                                        let art_rect = theme::snap_rect(
                                            p,
                                            Rect::from_center_size(inner.center(), natural * fit),
                                        );
                                        Image::new(&choice.texture)
                                            .corner_radius(5)
                                            .paint_at(ui, art_rect);
                                        if response.clicked() {
                                            picked = Some(choice.png.clone());
                                        }
                                    }
                                    if (row_index + 1) * cols < picker.covers.len() {
                                        ui.add_space(THUMB_GAP);
                                    }
                                }
                            });
                    }
                },
            );
            ui.separator();
            theme::footer(ui, |ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui.button("Choose a file…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Cover image", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    file = Some(path);
                }
            });
        });

        let index = picker.index;
        let saved_as = picker.saved_as.clone();
        if let Some(png) = picked {
            self.cover_picker = None;
            self.run(ctx, Change::CoverImage(index, saved_as, png));
        } else if let Some(path) = file {
            self.cover_picker = None;
            self.run(ctx, Change::Cover(index, saved_as, Some(path)));
        } else if cancel || modal.should_close() {
            self.cover_picker = None;
        } else if retry && let Some(picker) = &mut self.cover_picker {
            picker.start(ctx);
        }
    }
}
