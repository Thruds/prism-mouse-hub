#![cfg_attr(windows, windows_subsystem = "windows")]
mod tray;
mod audio;
mod controls;
mod device;
mod devices;
mod headset;
mod k70extras;
mod keyboard;
use controls::{Control, Material};
use device::{Change, Sensor, State};
use devices::{Devices, Page};
use eframe::egui::*;
use std::sync::mpsc::{self, Receiver};

const INK: Color32 = Color32::from_rgb(31, 49, 69);
const MUTED: Color32 = Color32::from_rgb(73, 99, 120);
const BLUE: Color32 = Color32::from_rgb(28, 112, 181);
fn text(s: impl Into<String>, n: f32, c: Color32) -> RichText {
    RichText::new(s).size(n).color(c)
}
fn glass(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    let p = ui.painter().clone();
    let mut background = None;
    let result = Frame::new()
        .corner_radius(18)
        .inner_margin(18)
        .shadow(Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(24),
        })
        .stroke(Stroke::new(1., Color32::WHITE))
        .show(ui, |ui| {
            background = Some(ui.painter().add(Shape::Noop));
            contents(ui);
        });
    let rect = result.response.rect.shrink(1.);
    let screen = ui.ctx().screen_rect();
    // Frost the same backdrop that lies behind each corner of the card.
    let frost = |pt: Pos2| {
        let pos = (pt - screen.min) / screen.size() * 2.;
        let x = pos.x.clamp(0., 1.9999);
        let y = pos.y.clamp(0., 1.9999);
        let i = x as usize + 3 * y as usize;
        let rgb = std::array::from_fn::<_, 3, _>(|ch| {
            let top = lerp(
                BACKDROP[i][ch] as f32..=BACKDROP[i + 1][ch] as f32,
                x.fract(),
            );
            let bottom = lerp(
                BACKDROP[i + 3][ch] as f32..=BACKDROP[i + 4][ch] as f32,
                x.fract(),
            );
            lerp(lerp(top..=bottom, y.fract())..=255., 0.49) as u8
        });
        Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 248)
    };
    let radius = 17.;
    let inner = rect.shrink(radius);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), frost(rect.center()));
    for (i, center) in [
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..=8 {
            let angle = (i as f32 - 1. + j as f32 / 8.) * std::f32::consts::FRAC_PI_2;
            let pt = center + Vec2::angled(angle) * radius;
            mesh.colored_vertex(pt, frost(pt));
        }
    }
    for i in 1..=36 {
        mesh.add_triangle(0, i, i % 36 + 1);
    }
    p.set(background.unwrap(), mesh);
}
fn pill(label: &str, on: bool) -> Control<'_> {
    Control::new(label, on.then_some(Material::White))
}
fn strip(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(Color32::from_rgb(222, 233, 237))
        .inner_margin(3)
        .corner_radius(11)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                body(ui);
            });
        });
}
fn caption(ui: &mut Ui, icon: &TextureHandle, title: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(27., 27.), Sense::hover());
        ui.painter()
            .rect_filled(r, 8., Color32::from_rgb(208, 239, 251));
        ui.painter().image(
            icon.id(),
            r.shrink(5.),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        ui.label(text(title, 15., INK).strong());
    });
}
fn hint(ui: &mut Ui, message: &str) {
    ui.add_space(3.);
    ui.add(Label::new(text(message, 13., MUTED)).wrap());
}
fn axis_card(ui: &mut Ui, title: &str, icon: &TextureHandle, values: &[u16], value: &mut u16) {
    glass(ui, |ui| {
        ui.set_width(ui.available_width());
        caption(ui, icon, title);
        let mut idx = values.partition_point(|v| v < value).min(values.len() - 1);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::hover());
        let segment = |offset: f32, w: f32| {
            Rect::from_min_size(
                pos2(row.left() + offset, row.center().y - 18.),
                vec2(w, 36.),
            )
        };
        let step = |ui: &mut Ui, r: Rect, label: &str, enabled: bool| {
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                ui.add_enabled(
                    enabled,
                    Control::new(label, Some(Material::Ice)).min_size(r.size()),
                )
            })
            .inner
            .clicked()
        };
        if step(ui, segment(0., 36.), "−", idx > 0) {
            idx -= 1;
        }
        let number = segment(44., 80.);
        let result = ui
            .scope_builder(UiBuilder::new().max_rect(number), |ui| {
                let editing = ui.memory(|m| m.has_focus(ui.next_auto_id()));
                if !editing {
                    ui.set_opacity(0.);
                }
                ui.style_mut().override_font_id = Some(FontId::proportional(26.));
                ui.spacing_mut().interact_size = number.size();
                let response = ui.add(
                    DragValue::new(value)
                        .range(values[0]..=values[values.len() - 1])
                        .speed(1.)
                        .min_decimals(0),
                );
                (response, editing)
            })
            .inner;
        if !result.1 {
            controls::centered(ui, number, &value.to_string(), 28., INK);
        }
        if result.0.changed() {
            idx = values
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| v.abs_diff(*value))
                .unwrap()
                .0;
        }
        controls::centered(ui, segment(125., 28.), "DPI", 13., MUTED);
        if step(ui, segment(161., 36.), "+", idx + 1 < values.len()) {
            idx += 1;
        }
        controls::slider(ui, &mut idx, values.len() - 1);
        strip(ui, |ui| {
            for v in [400, 800, 1600] {
                if let Ok(i) = values.binary_search(&v) {
                    if ui.add(pill(&v.to_string(), idx == i)).clicked() {
                        idx = i;
                    }
                }
            }
        });
        *value = values[idx];
        hint(
            ui,
            if title.starts_with("水平") {
                "DPIを上げると、同じ距離だけ左右に動かしたときにポインターが大きく移動します。"
            } else {
                "DPIを上げると、同じ距離だけ上下に動かしたときにポインターが大きく移動します。"
            },
        );
    });
}
fn toggle(ui: &mut Ui, on: &mut bool) {
    let (r, res) = ui.allocate_exact_size(vec2(46., 26.), Sense::click());
    if res.clicked() {
        *on = !*on;
    }
    controls::paint(
        ui,
        if *on { Material::On } else { Material::Off },
        r,
        Color32::WHITE,
    );
}
const BACKDROP: [[u8; 3]; 9] = [
    [255, 232, 212],
    [251, 244, 231],
    [211, 223, 254],
    [250, 236, 227],
    [238, 239, 232],
    [229, 225, 248],
    [250, 218, 231],
    [237, 228, 242],
    [193, 238, 235],
];
fn gradient(p: &Painter, r: Rect) {
    let mut m = Mesh::default();

    for (i, c) in BACKDROP.iter().enumerate() {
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
    bindings: device::bindings::Panel,
    presence: Option<(bool, bool)>,
    scan: Option<Receiver<device::Result<(bool, bool)>>>,
    next_scan: std::time::Instant,
    devices: Devices,
    live: Option<State>,
    draft: Sensor,
    rate: u8,
    tab: usize,
    linked: bool,
    icons: Vec<TextureHandle>,
    pending: Option<Receiver<device::Result<State>>>,
    msg: String,
    clicks: [u32; 3],
    trail: Vec<Pos2>,
}
impl App {
    fn run(&mut self, ctx: &Context, action: Option<Change>) {
        let wired = self.live.as_ref().is_some_and(|s| s.wired);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match action {
                Some(c) => device::apply(c, wired),
                None => device::read(),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn check_connection(&mut self, ctx: &Context) {
        use std::time::{Duration, Instant};
        ctx.request_repaint_after(Duration::from_secs(2));
        if self.pending.is_some() {
            return;
        }
        if let Some(result) = self.scan.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.scan = None;
            if let Ok(now) = result {
                let changed = self.presence.replace(now).is_some_and(|old| old != now);
                if changed || (self.live.is_none() && (now.0 || now.1)) {
                    self.live = None;
                    self.run(ctx, None);
                }
            }
        }
        if self.scan.is_none() && self.pending.is_none() && Instant::now() >= self.next_scan {
            self.next_scan =
                Instant::now() + Duration::from_secs(if self.live.is_some() { 2 } else { 5 });
            let (tx, rx) = mpsc::channel();
            self.scan = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(device::presence());
                ctx.request_repaint();
            });
        }
    }
    fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        if let Some(rx) = &self.pending {
            if let Ok(result) = rx.try_recv() {
                self.pending = None;
                match result {
                    Ok(s) => {
                        self.linked &= s.sensor.x == s.sensor.y;
                        self.draft = s.sensor.clone();
                        self.rate = s.rate;
                        self.live = Some(s);
                        self.msg = "実機から読み取り済み".into();
                    }
                    Err(e) => {
                        self.msg = if self.live.is_some() {
                            format!("{e} （前回の読取値を表示中）")
                        } else {
                            e
                        };
                    }
                }
            }
        }
        self.check_connection(ctx);
        let busy = self.pending.is_some();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(text(
                    self.live.as_ref().map_or("Logicool", |s| {
                        if s.wired {
                            "Logicool  /  USB 有線"
                        } else {
                            "Logicool  /  LIGHTSPEED"
                        }
                    }),
                    13.,
                    MUTED,
                ));
                ui.label(
                    text(
                        self.live.as_ref().map_or("PRO X 2", |s| s.name.as_str()),
                        36.,
                        INK,
                    )
                    .strong(),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!busy, pill("再読み込み", true).min_size(vec2(102., 32.)))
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
        strip(ui, |ui| {
            for (i, t) in [
                "センサー",
                "レポートレート",
                "入力テスト",
                "スイッチ・表面",
                "ボタン割り当て",
            ]
            .iter()
            .enumerate()
            {
                if ui.add(pill(t, self.tab == i)).clicked() {
                    if i == 4 && self.tab != 4 {
                        self.bindings.reset();
                    }
                    if self.tab == 4 && i != 4 && !busy {
                        self.run(ctx, None);
                    }
                    self.tab = i;
                }
            }
        });
        ui.add_space(14.);
        if self.tab == 4 {
            ui.add_enabled_ui(!busy, |ui| self.bindings.show(ui));
            return;
        }
        if self.tab == 2 {
            glass(ui, |ui| {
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
                    if ui.add(pill("リセット", true)).clicked() {
                        self.clicks = [0; 3];
                        self.trail.clear();
                    }
                });
                hint(ui, "線はポインターの軌跡、数字は枠内でクリックした回数です。「リセット」で両方を消去します。");
            });
            return;
        }
        let Some(s) = &self.live else { return };
        let mut action = None;
        ui.add_enabled_ui(!busy, |ui| {
            if self.tab == 0 {
                let old = self.draft.clone();
                ui.columns(2, |cols| {
                    axis_card(
                        &mut cols[0],
                        "水平感度   X",
                        &self.icons[0],
                        &s.choices[0],
                        &mut self.draft.x,
                    );
                    axis_card(
                        &mut cols[1],
                        "垂直感度   Y",
                        &self.icons[0],
                        &s.choices[1],
                        &mut self.draft.y,
                    );
                });
                if self.linked {
                    let v = if self.draft.x != old.x {
                        self.draft.x
                    } else {
                        self.draft.y
                    };
                    if s.choices.iter().all(|axis| axis.contains(&v)) {
                        self.draft.x = v;
                        self.draft.y = v;
                    } else {
                        self.linked = false;
                    }
                }
                ui.add_space(8.);
                ui.columns(2, |cols| {
                    glass(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(94.);
                        caption(ui, &self.icons[1], "X・Y を連動");
                        ui.horizontal(|ui| {
                            ui.set_min_height(36.);
                            let before = self.linked;
                            toggle(ui, &mut self.linked);
                            if !before && self.linked {
                                if s.choices[1].contains(&self.draft.x) {
                                    self.draft.y = self.draft.x;
                                } else {
                                    self.linked = false;
                                }
                            }
                            ui.label(text(if self.linked { "オン" } else { "オフ" }, 14., MUTED));
                        });
                        hint(ui, "オンにすると左右と上下が同じDPIになります。片方を調整すると、もう片方も変わります。");
                    });
                    glass(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(94.);
                        caption(ui, &self.icons[3], "リフトオフディスタンス");
                        strip(ui, |ui| {
                            for (i, label) in ["低", "中", "高"].iter().enumerate() {
                                if ui.add(pill(label, self.draft.lod == i as u8 + 1)).clicked() {
                                    self.draft.lod = i as u8 + 1;
                                }
                            }
                        });
                        hint(ui, "マウスを持ち上げたときに読み取りを止める高さです。「低」では少し浮かせるだけで反応が止まります。");
                    });
                });
                if self.draft != s.sensor {
                    action = Some(Change::Sensor(s.sensor.clone(), self.draft.clone()));
                }
            } else if self.tab == 3 {
                glass(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, &self.icons[0], "スイッチとゲーミングサーフェス");
                    if let Some(mode) = s.mode {
                        for (mask, title, names) in [
                            (1u8, "LIGHTFORCE", &["光学式", "ハイブリッド"][..]),
                            (6, "ゲーミングサーフェス", &["自動", "オン", "オフ"][..]),
                        ] {
                            ui.label(title);
                            strip(ui, |ui| {
                                for (i, label) in names.iter().enumerate() {
                                    let v = (i as u8) << mask.trailing_zeros();
                                    if ui.add(pill(label, mode & mask == v)).clicked()
                                        && mode & mask != v
                                    {
                                        action = Some(Change::Mode(mode, mask, v));
                                    }
                                }
                            });
                            hint(ui, if mask == 1 { "クリックの検出方式を切り替えます。光学式は応答速度、ハイブリッドは電池の持ちを重視します。" } else { "マウスパッドに合わせたセンサーの動作を切り替えます。「自動」では本体が判断します。" });
                        }
                    } else {
                        ui.label("この接続では読み取れません。");
                    }
                });
            } else {
                glass(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, &self.icons[2], "ポーリングレート");
                    let hz = 125u32 << self.rate;
                    ui.horizontal(|ui| {
                        ui.label(text(hz.to_string(), 45., INK).strong());
                        ui.label(text("Hz", 18., MUTED));
                    });
                    ui.label(format!("入力レポートの設定間隔   {} ms", 1000. / hz as f32));
                    ui.add_space(15.);
                    strip(ui, |ui| {
                        for &i in &s.rates {
                            let hz = 125u32 << i;
                            let label = if hz >= 1000 {
                                format!("{}K", hz / 1000)
                            } else {
                                hz.to_string()
                            };
                            if ui.add(pill(&label, i == self.rate)).clicked() {
                                self.rate = i;
                            }
                        }
                    });
                    hint(ui, "マウスがPCに動きを伝える頻度です。本体モードでは、使用中のプロファイルに現在の接続方式の値を保存します。");
                });
                if self.rate != s.rate {
                    action = Some(Change::Rate(s.rate, self.rate));
                }
            }
        });
        if self.tab == 3 {
            if action.is_some() {
                self.run(ctx, action);
            }
            return;
        }
        ui.add_space(14.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    action.is_some() && !busy,
                    Control::new("マウスに適用", Some(Material::Coral)).min_size(vec2(140., 38.)),
                )
                .clicked()
            {
                self.run(ctx, action.take());
            }
            if action.is_some() {
                ui.label(text("未適用の変更", 13., BLUE));
            }
            if self.tab == 0 {
                ui.label(text(
                    format!(
                        "1 cm の移動量　X {:.0}  /  Y {:.0} counts",
                        self.draft.x as f32 / 2.54,
                        self.draft.y as f32 / 2.54
                    ),
                    13.,
                    MUTED,
                ));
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
                glass(ui, |ui| {
                    ui.set_min_size(side.size() - vec2(38., 38.));
                    ui.label(text("Prism Hub", 26., INK).strong());
                    ui.label(text("デバイス設定", 13., MUTED));
                    ui.add_space(32.);
                    ui.label(text("デバイス", 13., MUTED));
                    ui.add_space(7.);
                    for (page, label) in [
                        (Page::Mouse, "PRO X 2"),
                        (Page::Audio, "A50 X"),
                        (Page::Keyboard, "K70 MAX"),
                    ] {
                        if ui
                            .add_enabled(
                                !self.devices.busy(),
                                pill(label, self.devices.page == page).min_size(vec2(150., 42.)),
                            )
                            .clicked()
                            && page != self.devices.page
                        {
                            self.devices.select(page, ctx);
                            if page == Page::Mouse && self.live.is_none() && self.pending.is_none()
                            {
                                self.run(ctx, None);
                            }
                        }
                    }
                    if self.devices.page == Page::Mouse {
                        ui.add_space(12.);
                        let (r, _) = ui.allocate_exact_size(vec2(150., 100.), Sense::hover());
                        mouse(ui.painter(), r.center(), 0.85);
                        if let Some(b) = self.live.as_ref().and_then(|s| s.battery) {
                            ui.label(text(format!("バッテリー   {b}%"), 14., INK));
                            ui.add(
                                ProgressBar::new(b as f32 / 100.)
                                    .desired_width(144.)
                                    .desired_height(5.)
                                    .fill(BLUE),
                            );
                        }
                    }
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.hyperlink_to(
                            text("Radix UI", 12., MUTED),
                            "https://www.radix-ui.com/themes",
                        )
                        .on_hover_text(concat!(
                            include_str!("../assets/Radix-Themes-LICENSE.txt"),
                            "\n",
                            include_str!("../assets/Radix-LICENSE.txt")
                        ));
                    });
                });
            });
            let main = Rect::from_min_max(
                pos2(side.right() + 20., body.top() + 6.),
                body.max - vec2(5., 0.),
            );
            ui.scope_builder(UiBuilder::new().max_rect(main), |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.devices.page {
                        Page::Mouse => self.show(ui, ctx),
                        _ => self.devices.show(ui, ctx, &self.icons),
                    });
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
            tray::install(cc);
            let ctx = &cc.egui_ctx;
            ctx.set_visuals(Visuals::light());
            controls::install(ctx);
            let mut f = FontDefinitions::default();
            if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\YuGothM.ttc") {
                f.font_data
                    .insert("jp".into(), FontData::from_owned(data).into());
                f.families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, "jp".into());
            }
            ctx.set_fonts(f);
            ctx.style_mut(|s| {
                for (style, size) in [
                    (TextStyle::Body, 14.),
                    (TextStyle::Button, 14.),
                    (TextStyle::Small, 13.),
                    (TextStyle::Heading, 18.),
                    (TextStyle::Monospace, 22.),
                ] {
                    s.text_styles.insert(style, FontId::proportional(size));
                }
                s.spacing.interact_size.y = 29.;
                s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(221, 237, 247);
                s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(232, 243, 251);
                s.visuals.widgets.inactive.fg_stroke.color = INK;
                s.visuals.widgets.inactive.corner_radius = 8.into();
                s.spacing.item_spacing = vec2(8., 7.);
                s.visuals.override_text_color = Some(INK);
                s.visuals.selection.bg_fill = Color32::from_rgb(169, 221, 249);
            });
            let mut app = App {
                bindings: Default::default(),
                presence: None,
                scan: None,
                next_scan: std::time::Instant::now(),
                devices: Devices::default(),
                live: None,
                draft: Sensor { x: 0, y: 0, lod: 0 },
                rate: 0,
                tab: 0,
                linked: true,
                icons: [
                    ("slider", include_bytes!("../assets/slider.rgba")),
                    ("link", include_bytes!("../assets/link-2.rgba")),
                    ("dashboard", include_bytes!("../assets/dashboard.rgba")),
                    ("target", include_bytes!("../assets/target.rgba")),
                ]
                .into_iter()
                .map(|(key, bytes)| {
                    ctx.load_texture(
                        key,
                        ColorImage::from_rgba_unmultiplied([32, 32], bytes),
                        TextureOptions::LINEAR,
                    )
                })
                .collect(),
                pending: None,
                msg: String::new(),
                clicks: [0; 3],
                trail: Vec::new(),
            };
            match std::env::args().nth(1).as_deref() {
                Some("--a50x-eq") => app.devices.open_eq(ctx),
                Some("--k70max-rgb") => app.devices.open_keyboard_extras(ctx, false),
                Some("--k70max-macros") => app.devices.open_keyboard_extras(ctx, true),
                Some("--mouse-buttons") => {
                    app.tab = 4;
                    app.run(ctx, None);
                }
                Some("--a50x") => app.devices.select(Page::Audio, ctx),
                Some("--k70max") => app.devices.select(Page::Keyboard, ctx),
                _ => app.run(ctx, None),
            }
            Ok(Box::new(app))
        }),
    )
}
