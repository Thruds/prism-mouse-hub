#![cfg_attr(windows, windows_subsystem = "windows")]
mod device;
use device::{Change, Sensor, State};
use eframe::egui::*;
use std::sync::mpsc::{self, Receiver};

const INK: Color32 = Color32::from_rgb(31, 49, 69);
const MUTED: Color32 = Color32::from_rgb(73, 99, 120);
const BLUE: Color32 = Color32::from_rgb(28, 112, 181);
fn text(s: impl Into<String>, n: f32, c: Color32) -> RichText {
    RichText::new(s).size(n).color(c)
}
fn glass() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(246, 252, 255, 158))
        .corner_radius(18)
        .stroke(Stroke::new(1., Color32::from_white_alpha(225)))
        .inner_margin(18)
}
fn choice(ui: &mut Ui, label: &str, on: bool) -> bool {
    ui.add(
        Button::new(text(label, 14., if on { BLUE } else { INK }))
            .min_size(vec2(52., 32.))
            .corner_radius(9)
            .fill(if on {
                Color32::from_rgb(203, 235, 253)
            } else {
                Color32::from_rgba_unmultiplied(237, 246, 251, 150)
            })
            .stroke(Stroke::new(
                1.,
                if on {
                    Color32::from_rgb(102, 179, 224)
                } else {
                    Color32::from_rgb(207, 222, 230)
                },
            )),
    )
    .clicked()
}
fn gradient(p: &Painter, r: Rect) {
    let mut m = Mesh::default();
    let colors = [
        [189, 226, 253],
        [223, 218, 251],
        [211, 197, 247],
        [229, 230, 249],
        [209, 237, 248],
        [229, 225, 248],
        [250, 218, 231],
        [237, 228, 242],
        [179, 246, 231],
    ];
    for (i, c) in colors.iter().enumerate() {
        m.colored_vertex(
            pos2(
                r.left() + r.width() * (i % 3) as f32 / 2.,
                r.top() + r.height() * (i / 3) as f32 / 2.,
            ),
            Color32::from_rgb(c[0], c[1], c[2]),
        );
    }
    for a in [0, 1, 3, 4] {
        m.add_triangle(a, a + 1, a + 3);
        m.add_triangle(a + 1, a + 4, a + 3);
    }
    p.add(m);
}
fn mouse(p: &Painter, c: Pos2, s: f32) {
    let r = Rect::from_center_size(c, vec2(52., 82.) * s);
    p.rect_filled(r, 24. * s, Color32::from_rgb(229, 245, 255));
    p.rect_stroke(r, 24. * s, Stroke::new(1.8, BLUE), StrokeKind::Inside);
    p.line_segment(
        [pos2(c.x, r.top() + 2.), pos2(c.x, c.y - 4. * s)],
        Stroke::new(1.4, BLUE),
    );
    p.rect_filled(
        Rect::from_center_size(c - vec2(0., 19. * s), vec2(6., 16.) * s),
        3.,
        BLUE,
    );
}
struct App {
    live: Option<State>,
    draft: Sensor,
    rate: u8,
    tab: usize,
    pending: Option<Receiver<device::Result<State>>>,
    msg: String,
    clicks: [u32; 3],
    trail: Vec<Pos2>,
}
impl App {
    fn run(&mut self, ctx: &Context, action: Option<Change>) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match action {
                Some(c) => device::apply(c),
                None => device::read(),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        if let Some(rx) = &self.pending {
            if let Ok(result) = rx.try_recv() {
                self.pending = None;
                match result {
                    Ok(s) => {
                        self.draft = s.sensor.clone();
                        self.rate = s.rate;
                        self.live = Some(s);
                        self.msg = "実機から読み取り済み".into();
                    }
                    Err(e) => {
                        self.live = None;
                        self.msg = e;
                    }
                }
            }
        }
        let busy = self.pending.is_some();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(text("Logicool  /  LIGHTSPEED", 13., MUTED));
                ui.label(
                    text(
                        self.live.as_ref().map_or("レシーバー", |s| s.name.as_str()),
                        36.,
                        INK,
                    )
                    .strong(),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!busy, Button::new("再読み込み").min_size(vec2(102., 32.)))
                    .clicked()
                {
                    self.run(ctx, None);
                }
            });
        });
        ui.add_space(7.);
        ui.label(text(
            if busy {
                "マウスと通信中…"
            } else {
                &self.msg
            },
            14.,
            MUTED,
        ));
        ui.add_space(20.);
        ui.horizontal(|ui| {
            for (i, t) in ["センサー", "レポートレート", "入力テスト"]
                .iter()
                .enumerate()
            {
                if choice(ui, t, self.tab == i) {
                    self.tab = i;
                }
            }
        });
        ui.add_space(14.);
        if self.tab == 2 {
            glass().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.heading("入力テスト");
                ui.label("この枠の中でマウスを動かしたり、クリックしたりしてください。");
                let (r, res) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 164.), Sense::click());
                ui.painter()
                    .rect_filled(r, 12., Color32::from_rgb(224, 242, 249));
                let painter = ui.painter_at(r);
                for i in 1..16 {
                    let x = r.left() + r.width() * i as f32 / 16.;
                    painter.vline(
                        x,
                        r.y_range(),
                        Stroke::new(1., Color32::from_white_alpha(150)),
                    );
                }
                if let Some(p) = res.hover_pos() {
                    if self.trail.last() != Some(&p) {
                        self.trail.push(p);
                        if self.trail.len() > 90 {
                            self.trail.remove(0);
                        }
                    }
                } else {
                    self.trail.clear();
                }
                for pts in self.trail.windows(2) {
                    painter.line_segment([pts[0], pts[1]], Stroke::new(2., BLUE));
                }
                for (i, b) in [
                    PointerButton::Primary,
                    PointerButton::Middle,
                    PointerButton::Secondary,
                ]
                .iter()
                .enumerate()
                {
                    if res.clicked_by(*b) {
                        self.clicks[i] += 1;
                    }
                }
                ui.horizontal(|ui| {
                    for (i, s) in ["左", "中央", "右"].iter().enumerate() {
                        ui.label(format!("{s}  {} 回    ", self.clicks[i]));
                    }
                    if ui.button("リセット").clicked() {
                        self.clicks = [0; 3];
                        self.trail.clear();
                    }
                });
            });
            return;
        }
        let Some(s) = &self.live else { return };
        let mut action = None;
        ui.add_enabled_ui(!busy, |ui| {
            if self.tab == 0 {
                ui.columns(2, |cols| {
                    for (a, col) in cols.iter_mut().enumerate() {
                        glass().show(col, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(text(
                                if a == 0 {
                                    "水平感度   /   X"
                                } else {
                                    "垂直感度   /   Y"
                                },
                                15.,
                                MUTED,
                            ));
                            let value = if a == 0 {
                                &mut self.draft.x
                            } else {
                                &mut self.draft.y
                            };
                            ui.horizontal(|ui| {
                                ui.label(text(value.to_string(), 36., INK).strong());
                                ui.label(text("DPI", 15., MUTED));
                            });
                            let vals = &s.choices[a];
                            ComboBox::from_id_salt(("dpi", a))
                                .width(ui.available_width() - 10.)
                                .selected_text(format!("{} DPI", value))
                                .show_ui(ui, |ui| {
                                    ui.spacing_mut().interact_size.y = 24.;
                                    ScrollArea::vertical()
                                        .id_salt(a)
                                        .max_height(210.)
                                        .show_rows(ui, 24., vals.len(), |ui, range| {
                                            for i in range {
                                                ui.selectable_value(
                                                    value,
                                                    vals[i],
                                                    vals[i].to_string(),
                                                );
                                            }
                                        });
                                });
                            ui.add_space(5.);
                            ui.horizontal_wrapped(|ui| {
                                for v in [400, 800, 1600] {
                                    if vals.contains(&v) && choice(ui, &v.to_string(), *value == v)
                                    {
                                        *value = v;
                                    }
                                }
                            });
                        });
                    }
                });
                ui.add_space(12.);
                glass().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading("リフトオフディスタンス");
                    ui.label(text(
                        "マウスを持ち上げたときに、センサーが反応を止める高さ",
                        14.,
                        MUTED,
                    ));
                    ui.add_space(8.);
                    ui.horizontal(|ui| {
                        for (i, label) in ["低", "中", "高"].iter().enumerate() {
                            if choice(ui, label, self.draft.lod == i as u8) {
                                self.draft.lod = i as u8;
                            }
                        }
                    });
                });
                ui.add_space(12.);
                glass().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(text("移動量のプレビュー", 16., INK).strong());
                    ui.label(text(
                        "マウスを 1 cm 動かしたときの理論カウント数",
                        13.,
                        MUTED,
                    ));
                    let scale = self.draft.x.max(self.draft.y) as f32;
                    for (axis, v, color) in [
                        ("X", self.draft.x, BLUE),
                        ("Y", self.draft.y, Color32::from_rgb(123, 108, 178)),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(text(axis, 13., MUTED));
                            let (r, _) = ui.allocate_exact_size(
                                vec2((ui.available_width() - 100.).max(20.), 7.),
                                Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(r, 4., Color32::from_rgb(215, 231, 238));
                            let mut bar = r;
                            bar.set_width(r.width() * v as f32 / scale);
                            ui.painter().rect_filled(bar, 4., color);
                            ui.label(text(format!("{:.0} counts", v as f32 / 2.54), 13., INK));
                        });
                    }
                });
                if self.draft != s.sensor {
                    action = Some(Change::Sensor(s.sensor.clone(), self.draft.clone()));
                }
            } else {
                glass().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(text("レポートレート", 16., MUTED));
                    let hz = 125u32 << self.rate;
                    ui.horizontal(|ui| {
                        ui.label(text(hz.to_string(), 45., INK).strong());
                        ui.label(text("Hz", 18., MUTED));
                    });
                    ui.label(format!("入力レポートの設定間隔   {} ms", 1000. / hz as f32));
                    ui.add_space(15.);
                    ui.horizontal_wrapped(|ui| {
                        for &i in &s.rates {
                            if choice(ui, &(125u32 << i).to_string(), i == self.rate) {
                                self.rate = i;
                            }
                        }
                    });
                });
                if self.rate != s.rate {
                    action = Some(Change::Rate(s.rate, self.rate));
                }
            }
        });
        ui.add_space(14.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    action.is_some() && !busy,
                    Button::new("マウスに適用").min_size(vec2(128., 36.)),
                )
                .clicked()
            {
                self.run(ctx, action.take());
            }
            if action.is_some() {
                ui.label(text("未適用の変更", 13., BLUE));
            }
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let all = ui.max_rect();
            gradient(ui.painter(), all);
            let body = all.shrink(16.);
            let side = Rect::from_min_size(body.min, vec2(192., body.height()));
            ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                glass().show(ui, |ui| {
                    ui.set_min_size(side.size() - vec2(38., 38.));
                    ui.label(text("Prism Hub", 26., INK).strong());
                    ui.label(text("デバイス設定", 13., MUTED));
                    ui.add_space(32.);
                    ui.label(text("接続デバイス", 13., MUTED));
                    ui.add_space(7.);
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(128, 203, 250, 80))
                        .corner_radius(12)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.set_min_width(130.);
                            ui.label(
                                text(self.live.as_ref().map_or("Logicool", |s| &s.name), 19., INK)
                                    .strong(),
                            );
                            ui.label(text("USB レシーバー", 12., MUTED));
                        });
                    ui.add_space(16.);
                    let (r, _) = ui.allocate_exact_size(vec2(150., 120.), Sense::hover());
                    mouse(ui.painter(), r.center(), 1.);
                    if let Some(b) = self.live.as_ref().and_then(|s| s.battery) {
                        ui.label(text(format!("バッテリー   {b}%"), 14., INK));
                        ui.add_space(5.);
                        ui.add(
                            ProgressBar::new(b as f32 / 100.)
                                .desired_width(144.)
                                .desired_height(5.)
                                .fill(Color32::from_rgb(59, 165, 183)),
                        );
                    }
                });
            });
            let main = Rect::from_min_max(
                pos2(side.right() + 20., body.top() + 6.),
                body.max - vec2(5., 0.),
            );
            ui.scope_builder(UiBuilder::new().max_rect(main), |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.show(ui, ctx));
            });
        });
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "Prism Hub",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([1040., 660.])
                .with_min_inner_size([800., 540.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let ctx = &cc.egui_ctx;
            ctx.set_visuals(Visuals::light());
            let mut f = FontDefinitions::default();
            if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\YuGothM.ttc") {
                f.font_data
                    .insert("jp".into(), FontData::from_owned(data).into());
                f.families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .push("jp".into());
            }
            ctx.set_fonts(f);
            ctx.style_mut(|s| {
                s.spacing.item_spacing = vec2(8., 7.);
                s.visuals.override_text_color = Some(INK);
                s.visuals.selection.bg_fill = Color32::from_rgb(169, 221, 249);
            });
            let mut app = App {
                live: None,
                draft: Sensor { x: 0, y: 0, lod: 0 },
                rate: 0,
                tab: 0,
                pending: None,
                msg: String::new(),
                clicks: [0; 3],
                trail: Vec::new(),
            };
            app.run(ctx, None);
            Ok(Box::new(app))
        }),
    )
}
