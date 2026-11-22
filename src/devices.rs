use super::*;
use crate::{audio, keyboard};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Page {
    #[default]
    Mouse,
    Audio,
    Keyboard,
}
enum Data {
    Audio(Vec<audio::Endpoint>),
    Keyboard(keyboard::Settings),
}
enum Job {
    Audio(Option<(String, audio::Edit)>),
    Keyboard(Option<keyboard::Edit>),
}
#[derive(Default)]
pub struct Devices {
    pub page: Page,
    pending: Option<Receiver<Result<Data, String>>>,
    endpoints: Vec<audio::Endpoint>,
    levels: Vec<usize>,
    keyboard: Option<keyboard::Settings>,
    light: usize,
    rate: u16,
    message: String,
}
impl Devices {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, ctx: &Context, job: Job) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.message = "デバイスと通信中…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match job {
                Job::Audio(edit) => audio::access(edit)
                    .map(Data::Audio)
                    .map_err(|e| e.to_string()),
                Job::Keyboard(edit) => keyboard::access(edit).map(Data::Keyboard),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn select(&mut self, page: Page, ctx: &Context) {
        if self.busy() {
            return;
        }
        self.page = page;
        match page {
            Page::Audio => self.start(ctx, Job::Audio(None)),
            Page::Keyboard => self.start(ctx, Job::Keyboard(None)),
            Page::Mouse => {}
        }
    }
    fn receive(&mut self) {
        let Some(res) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        self.pending = None;
        self.message = "デバイスから読み取り済み".into();
        match res {
            Ok(Data::Audio(es)) => {
                self.levels = es
                    .iter()
                    .map(|e| (e.level * 100.).round() as usize)
                    .collect();
                self.endpoints = es;
            }
            Ok(Data::Keyboard(k)) => {
                self.light = (k.brightness as f32 / 10.).round() as usize;
                self.rate = k.rate;
                self.keyboard = Some(k);
            }
            Err(e) => {
                self.message = e;
                self.endpoints.clear();
                self.keyboard = None;
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, ctx: &Context, icons: &[TextureHandle]) {
        self.receive();
        let busy = self.busy();
        let (brand, title) = if self.page == Page::Audio {
            ("Logicool  /  ASTRO", "A50 X")
        } else {
            ("CORSAIR  /  USB", "K70 MAX")
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(text(brand, 13., MUTED));
                ui.label(text(title, 36., INK).strong());
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!busy, pill("再読み込み", true).min_size(vec2(102., 32.)))
                    .clicked()
                {
                    self.select(self.page, ctx);
                }
            });
        });
        ui.label(text(&self.message, 14., MUTED));
        ui.add_space(14.);
        let mut job = None;
        ui.add_enabled_ui(!self.busy(), |ui| {
            if self.page == Page::Audio {
                for (e, level) in self.endpoints.iter().zip(&mut self.levels) {
                    ui.push_id(&e.id, |ui| {
                        glass(ui, |ui| {
                            ui.set_width(ui.available_width());
                            caption(ui, &icons[0], &e.name);
                            ui.horizontal(|ui| {
                                ui.label(text(format!("{} %", level), 24., INK));
                                let label = if e.muted {
                                    "ミュート解除"
                                } else {
                                    "ミュート"
                                };
                                if ui.add(pill(label, e.muted)).clicked() {
                                    job = Some(Job::Audio(Some((
                                        e.id.clone(),
                                        audio::Edit::Mute(!e.muted),
                                    ))));
                                }
                                if ui
                                    .add_enabled(
                                        *level != (e.level * 100.).round() as usize,
                                        pill("音量を適用", true),
                                    )
                                    .clicked()
                                {
                                    job = Some(Job::Audio(Some((
                                        e.id.clone(),
                                        audio::Edit::Level(*level as f32 / 100.),
                                    ))));
                                }
                            });
                            controls::slider(ui, level, 100);
                        })
                    });
                    ui.add_space(8.);
                }
            } else if let Some(k) = self.keyboard {
                glass(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, &icons[0], "バックライト輝度");
                    ui.horizontal(|ui| {
                        ui.label(text(format!("{} %", self.light), 28., INK));
                        if ui
                            .add_enabled(
                                self.light != (k.brightness as f32 / 10.).round() as usize,
                                pill("輝度を適用", true),
                            )
                            .clicked()
                        {
                            job = Some(Job::Keyboard(Some(keyboard::Edit::Brightness(
                                k.brightness,
                                self.light as u16 * 10,
                            ))));
                        }
                    });
                    controls::slider(ui, &mut self.light, 100);
                });
                ui.add_space(12.);
                glass(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, &icons[2], "ポーリングレート");
                    ui.horizontal(|ui| {
                        ui.label(text(format!("{} Hz", 125u16 << (self.rate - 1)), 28., INK));
                        if ui
                            .add_enabled(self.rate != k.rate, pill("レートを適用", true))
                            .clicked()
                        {
                            job =
                                Some(Job::Keyboard(Some(keyboard::Edit::Rate(k.rate, self.rate))));
                        }
                    });
                    strip(ui, |ui| {
                        for r in 1..=k.max_rate {
                            if ui
                                .add(pill(&(125u16 << (r - 1)).to_string(), r == self.rate))
                                .clicked()
                            {
                                self.rate = r;
                            }
                        }
                    });
                });
            }
        });
        if let Some(job) = job {
            self.start(ctx, job);
        }
    }
}
