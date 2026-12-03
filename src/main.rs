#![cfg_attr(windows, windows_subsystem = "windows")]
mod audio;
mod controls;
mod device;
mod devices;
mod headset;
mod k70extras;
mod keyboard;
mod shell;
mod tray;
use controls::{Control, Material};
use device::{Change, Sensor, State};
use devices::{Devices, Page};
use eframe::egui::*;
use std::sync::mpsc::{self, Receiver};

const INK: Color32 = Color32::from_rgb(26, 45, 72);
const MUTED: Color32 = Color32::from_rgb(71, 94, 122);
const BLUE: Color32 = Color32::from_rgb(20, 94, 190);
fn text(s: impl Into<String>, n: f32, c: Color32) -> RichText {
    RichText::new(s).size(n).color(c)
}
fn glass(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    Frame::new()
        .corner_radius(17)
        .inner_margin(if ui.ctx().screen_rect().height() < 610. {
            12
        } else {
            16
        })
        .fill(Color32::from_rgba_unmultiplied(249, 252, 255, 207))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(49, 76, 122, 24),
        })
        .stroke(Stroke::new(1., Color32::WHITE))
        .show(ui, contents);
}
fn pill(label: &str, on: bool) -> Control<'_> {
    Control::new(label, on.then_some(Material::White))
}
fn strip(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(Color32::from_rgb(221, 232, 247))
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
    ui.add(Label::new(text(message, 13., MUTED)).wrap());
}
fn axis_card(ui: &mut Ui, title: &str, icon: &TextureHandle, values: &[u16], value: &mut u16) {
    glass(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(189.);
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
            for v in [400, 800, 1600, 3200] {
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
                "左右の感度です。数値をクリックして直接入力できます。"
            } else {
                "上下の感度です。数値を上げると動きが速くなります。"
            },
        );
    });
}
fn toggle(ui: &mut Ui, on: &mut bool) {
    let (r, res) = ui.allocate_exact_size(vec2(46., 26.), Sense::click());
    if res.clicked() {
        *on = !*on;
    }
    if res.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            15.,
            Stroke::new(1., BLUE),
            StrokeKind::Outside,
        );
    }
    controls::paint(
        ui,
        if *on { Material::On } else { Material::Off },
        r,
        Color32::WHITE,
    );
}
const BACKDROP: [[u8; 3]; 9] = [
    [222, 239, 255],
    [239, 244, 255],
    [225, 224, 255],
    [226, 247, 246],
    [237, 242, 252],
    [233, 238, 254],
    [221, 235, 254],
    [249, 235, 243],
    [208, 242, 244],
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
struct App {
    bindings: device::bindings::Panel,
    refresh_at: Option<std::time::Instant>,
    preserve_sensor: bool,
    preserve_rate: bool,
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
        self.preserve_sensor = self.live.as_ref().is_some_and(|s| self.draft != s.sensor)
            && matches!(action, Some(Change::Rate(..) | Change::Mode(..)));
        self.preserve_rate = self.live.as_ref().is_some_and(|s| self.rate != s.rate)
            && matches!(action, Some(Change::Sensor(..) | Change::Mode(..)));
        self.refresh_at = None;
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
        if tray::changed() {
            self.refresh_at = Some(Instant::now() + Duration::from_millis(450));
        }
        if self.pending.is_some() || self.bindings.busy() {
            return;
        }
        // A wireless mouse can wake without a USB arrival event. Retry on actual
        // motion inside the window instead of probing a sleeping receiver in a loop.
        if self.live.is_none()
            && self.msg.starts_with("応答がありません")
            && ctx.input(|i| i.pointer.delta() != Vec2::ZERO)
            && self
                .refresh_at
                .is_none_or(|at| at > Instant::now() + Duration::from_millis(450))
        {
            self.refresh_at = Some(Instant::now() + Duration::from_millis(150));
        }
        if self.refresh_at.is_none() && !tray::watching() {
            self.refresh_at = Some(Instant::now() + Duration::from_secs(45));
        }
        if let Some(at) = self.refresh_at {
            let wait = at.saturating_duration_since(Instant::now());
            if !wait.is_zero() {
                ctx.request_repaint_after(wait);
            } else {
                self.run(ctx, None);
                if let Some(s) = &self.live {
                    self.preserve_sensor = s.sensor != self.draft;
                    self.preserve_rate = s.rate != self.rate;
                }
            }
        }
    }
    fn receive(&mut self) {
        if let Some(rx) = &self.pending {
            if let Ok(result) = rx.try_recv() {
                self.pending = None;
                match result {
                    Ok(s) => {
                        let same_link = self.live.as_ref().is_some_and(|old| old.wired == s.wired);
                        if !same_link || !self.preserve_sensor {
                            self.linked &= s.sensor.x == s.sensor.y;
                            self.draft = s.sensor.clone();
                        }
                        if !same_link || !self.preserve_rate || !s.rates.contains(&self.rate) {
                            self.rate = s.rate;
                        }
                        if !same_link {
                            self.bindings.reset();
                        }
                        self.live = Some(s);
                        self.msg.clear();
                    }
                    Err(e) => {
                        if e.contains("接続してください") || e.starts_with("応答がありません")
                        {
                            self.live = None;
                            self.bindings.reset();
                        }
                        self.msg = if self.live.is_some() {
                            format!("{e} （前回の読取値を表示中）")
                        } else {
                            e
                        };
                    }
                }
            }
        }
    }
    fn show(&mut self, ui: &mut Ui, ctx: &Context) {
        self.check_connection(ctx);
        let busy = self.pending.is_some();
        let title = self.live.as_ref().map_or("PRO X 2", |s| s.name.as_str());
        let connection = self.live.as_ref().map_or("未接続", |s| {
            if s.wired {
                "USB 有線"
            } else {
                "LIGHTSPEED"
            }
        });
        if shell::header(
            ui,
            title,
            connection,
            busy || self.bindings.busy(),
            &self.msg,
        ) {
            if self.tab == 4 {
                self.bindings.reset();
            }
            self.run(ctx, None);
        }
        strip(ui, |ui| {
            for (i, t) in [
                "センサー",
                "ポーリングレート",
                "入力テスト",
                "スイッチ・表面",
                "ボタン割り当て",
            ]
            .iter()
            .enumerate()
            {
                if ui
                    .add_enabled(!self.bindings.busy(), pill(t, self.tab == i))
                    .clicked()
                {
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
        ui.add_space(6.);
        ScrollArea::vertical()
            .id_salt(("mouse", self.tab))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.settings(ui, ctx);
                ui.add_space(if ctx.screen_rect().height() < 610. {
                    3.
                } else {
                    10.
                });
            });
    }
    fn settings(&mut self, ui: &mut Ui, ctx: &Context) {
        let busy = self.pending.is_some();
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
        let Some(s) = &self.live else {
            glass(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.heading(if busy {
                    "マウスの応答を待っています"
                } else {
                    "マウスの接続を確認"
                });
                hint(ui, "USBケーブルかレシーバーを接続してください。スリープ中なら、この画面の上でマウスを動かすと再接続を試みます。");
                if !busy && ui.add(pill("もう一度接続", true)).clicked() {
                    self.run(ctx, None);
                }
            });
            return;
        };
        if self.tab == 4 {
            ui.add_enabled_ui(!busy, |ui| self.bindings.show(ui));
            return;
        }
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
                        ui.set_min_height(109.);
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
                        hint(ui, "左右と上下に同じDPIを使います。オンにするとXの値にそろいます。");
                    });
                    glass(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(109.);
                        caption(ui, &self.icons[3], "リフトオフディスタンス");
                        strip(ui, |ui| {
                            for (i, label) in ["低", "中", "高"].iter().enumerate() {
                                if ui.add(pill(label, self.draft.lod == i as u8 + 1)).clicked() {
                                    self.draft.lod = i as u8 + 1;
                                }
                            }
                        });
                        hint(ui, "マウスを持ち上げたときに、センサーが反応しなくなる高さです。");
                    });
                });
                if old != self.draft {
                    ctx.request_repaint();
                }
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
        ui.add_space(if ctx.screen_rect().height() < 610. {
            2.
        } else {
            8.
        });
        let dirty = action.is_some();
        let mut apply = false;
        ui.horizontal_wrapped(|ui| {
            apply = ui
                .add_enabled(
                    dirty && !busy,
                    Control::new("マウスに適用", Some(Material::Coral)).min_size(vec2(136., 36.)),
                )
                .clicked();
            if dirty {
                if ui.add_enabled(!busy, pill("編集を戻す", true)).clicked() {
                    if self.tab == 0 {
                        self.draft = s.sensor.clone();
                        self.linked &= self.draft.x == self.draft.y;
                    } else {
                        self.rate = s.rate;
                    }
                }
                ui.label(text("未適用", 13., BLUE));
            } else if self.tab == 0 {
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
        if apply {
            self.run(ctx, action);
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if tray::hidden() {
            return;
        }
        self.receive();
        self.bindings.receive();
        self.devices.receive(ctx);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let all = ui.max_rect();
            gradient(ui.painter(), all);
            let compact = all.width() < 920.;
            let body = all.shrink(if compact { 10. } else { 16. });
            let side = Rect::from_min_size(
                body.min,
                vec2(if compact { 165. } else { 204. }, body.height()),
            );
            ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                self.sidebar(ui, ctx, side)
            });
            let main = Rect::from_min_max(
                pos2(
                    side.right() + if compact { 14. } else { 22. },
                    body.top() + 3.,
                ),
                body.max - vec2(4., 0.),
            );
            ui.scope_builder(UiBuilder::new().max_rect(main), |ui| {
                match self.devices.page {
                    Page::Mouse => self.show(ui, ctx),
                    _ => self.devices.show(ui, ctx, &self.icons),
                }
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
            ctx.set_theme(Theme::Light);
            ctx.set_visuals(Visuals::light());
            controls::install(ctx);
            let mut f = FontDefinitions::default();
            let fonts = std::path::PathBuf::from(
                std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()),
            )
            .join("Fonts");
            if let Some(data) = [
                "BIZ-UDGothicR.ttc",
                "YuGothM.ttc",
                "meiryo.ttc",
                "msgothic.ttc",
            ]
            .iter()
            .find_map(|file| std::fs::read(fonts.join(file)).ok())
            {
                f.font_data
                    .insert("jp".into(), FontData::from_owned(data).into());
                f.families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(1, "jp".into());
            }
            ctx.set_fonts(f);
            ctx.style_mut_of(Theme::Light, |s| {
                for (style, size) in [
                    (TextStyle::Body, 14.),
                    (TextStyle::Button, 14.),
                    (TextStyle::Small, 13.),
                    (TextStyle::Heading, 18.),
                    (TextStyle::Monospace, 16.),
                ] {
                    s.text_styles.insert(style, FontId::proportional(size));
                }
                s.animation_time = tray::animation_time();
                s.spacing.interact_size.y = 29.;
                s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(221, 237, 247);
                s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(232, 243, 251);
                s.visuals.widgets.inactive.fg_stroke.color = INK;
                s.visuals.widgets.inactive.corner_radius = 8.into();
                s.spacing.item_spacing = vec2(10., 6.);
                s.spacing.button_padding = vec2(8., 5.);
                s.spacing.combo_width = 150.;
                s.visuals.override_text_color = Some(INK);
                s.visuals.selection.bg_fill = Color32::from_rgb(169, 221, 249);
            });
            let mut app = App {
                bindings: Default::default(),
                refresh_at: None,
                preserve_sensor: false,
                preserve_rate: false,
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
