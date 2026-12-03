use super::*;
use crate::{audio, keyboard};
use headset::eq::{Equalizer, Target};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Page {
    #[default]
    Mouse,
    Audio,
    Keyboard,
}
enum Data {
    Eq(Equalizer),
    Keys(keyboard::keys::Table),
    Audio(Vec<audio::Endpoint>),
    Headset(headset::Status),
    Keyboard(keyboard::Settings),
}
enum Job {
    Eq(Target, Option<(Equalizer, Equalizer)>),
    Keys(u8),
    SaveKey(keyboard::keys::Table, usize, Vec<u8>),
    Headset(Option<(headset::Field, u8, u8)>),
    Audio(Option<(String, audio::Edit)>),
    Keyboard(Option<keyboard::Edit>),
}
#[derive(Default)]
pub struct Devices {
    pub page: Page,
    pending: Option<Receiver<Result<Data, String>>>,
    applying: bool,
    endpoints: Vec<audio::Endpoint>,
    levels: Vec<usize>,
    keyboard: Option<keyboard::Settings>,
    light: usize,
    rate: u16,
    message: String,
    headset: Option<headset::Status>,
    hardware_levels: [usize; 3],
    audio_tab: usize,
    keyboard_tab: usize,
    extras: crate::k70extras::K70Extras,
    eq: Option<(Equalizer, Equalizer)>,
    eq_band: usize,
    keys: Option<keyboard::keys::Table>,
    key_index: usize,
    key_draft: Vec<u8>,
}
// Re-reading after Apply must not discard an edit in a different control.
fn merge_value<T: PartialEq + Copy>(
    draft: &mut T,
    previous: Option<T>,
    current: T,
    applying: bool,
) {
    if !applying || previous != Some(current) {
        *draft = current;
    }
}

fn eq_graph(ui: &mut Ui, eq: &mut Equalizer, selected: &mut usize) {
    let bands = eq.frequency_order();
    let height = if ui.ctx().screen_rect().height() < 610. {
        122.
    } else {
        154.
    };
    let scale = (height - 64.) / 12.;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(r, 12., Color32::from_rgb(232, 241, 253));
    let graph = r.shrink2(vec2(6., 0.));
    let step = graph.width() / 10.;
    let zero = graph.center().y - 2.;
    for (column, index) in bands.into_iter().enumerate() {
        let x = graph.left() + step * (column as f32 + 0.5);
        let hit = Rect::from_center_size(pos2(x, r.center().y), vec2(step - 2., r.height() - 8.));
        let response = ui
            .interact(hit, ui.id().with(("band", index)), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        let (hz, mut db) = eq.band(index);
        if response.clicked() || response.dragged() || response.gained_focus() {
            *selected = index;
        }
        if response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                eq.set_band(index, hz, (zero - pos.y) / scale);
                db = eq.band(index).1;
            }
        }
        response.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::SelectableLabel,
                ui.is_enabled(),
                *selected == index,
                format!("{hz} Hz, {db:+.2} dB"),
            )
        });
        let is_selected = *selected == index;
        if is_selected || response.hovered() {
            painter.rect_filled(
                hit,
                9.,
                Color32::from_white_alpha(if is_selected { 235 } else { 125 }),
            );
        }
        if response.has_focus() {
            painter.rect_stroke(hit, 9., Stroke::new(1., BLUE), StrokeKind::Inside);
        }
        let ink = if is_selected { BLUE } else { MUTED };
        let y = zero - db * scale;
        painter.line_segment(
            [pos2(x, zero - 6. * scale), pos2(x, zero + 6. * scale)],
            Stroke::new(4., Color32::from_rgb(199, 217, 238)),
        );
        painter.hline(
            (x - 9.)..=(x + 9.),
            zero,
            Stroke::new(1., Color32::from_rgb(157, 177, 202)),
        );
        painter.line_segment(
            [pos2(x, zero), pos2(x, y)],
            Stroke::new(
                5.,
                if is_selected {
                    BLUE
                } else {
                    Color32::from_rgb(67, 152, 235)
                },
            ),
        );
        painter.circle_filled(pos2(x, y), 6., Color32::WHITE);
        painter.circle_stroke(
            pos2(x, y),
            5.5,
            Stroke::new(
                2.,
                if is_selected {
                    BLUE
                } else {
                    Color32::from_rgb(74, 157, 236)
                },
            ),
        );
        painter.text(
            pos2(x, r.top() + 15.),
            Align2::CENTER_CENTER,
            format!("{db:+.2}"),
            FontId::proportional(12.),
            ink,
        );
        painter.text(
            pos2(x, r.bottom() - 15.),
            Align2::CENTER_CENTER,
            hz.to_string(),
            FontId::proportional(13.),
            ink,
        );
    }
}

impl Devices {
    pub fn open_eq(&mut self, ctx: &Context) {
        self.audio_tab = 2;
        self.select(Page::Audio, ctx);
    }
    pub fn open_keyboard_extras(&mut self, ctx: &Context, macros: bool) {
        self.keyboard_tab = if macros { 2 } else { 3 };
        self.select(Page::Keyboard, ctx);
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.extras.macros.busy() || self.extras.rgb.busy()
    }
    fn start(&mut self, ctx: &Context, job: Job) {
        let (tx, rx) = mpsc::channel();
        self.applying = matches!(
            job,
            Job::Headset(Some(_)) | Job::Keyboard(Some(_)) | Job::Audio(Some(_))
        );
        self.pending = Some(rx);
        self.message.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match job {
                Job::Eq(t, e) => headset::eq::access(t, e).map(Data::Eq),
                Job::Keys(file) => keyboard::keys::load(file).map(Data::Keys),
                Job::SaveKey(table, index, record) => {
                    keyboard::keys::save(table, index, record).map(Data::Keys)
                }
                Job::Headset(edit) => headset::access(edit).map(Data::Headset),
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
            Page::Audio if self.audio_tab >= 2 => {
                self.eq = None;
                self.start(ctx, Job::Eq(self.eq_target(), None))
            }
            Page::Audio if self.audio_tab == 0 => self.start(ctx, Job::Headset(None)),
            Page::Audio => self.start(ctx, Job::Audio(None)),
            Page::Keyboard => self.start(ctx, Job::Keyboard(None)),
            Page::Mouse => {}
        }
    }
    pub fn summary(&self, ui: &mut Ui) {
        match self.page {
            Page::Audio => {
                if let Some(s) = self.headset {
                    if s.battery <= 100 {
                        shell::battery(ui, s.battery);
                    }
                    shell::reading(ui, "音量", &format!("{} / 21", s.levels[0]));
                    shell::reading(ui, "バランス", &format!("{} / 12", s.mix));
                } else if let Some((eq, _)) = &self.eq {
                    shell::reading(
                        ui,
                        "EQ",
                        if eq.target == Target::Playback {
                            "再生"
                        } else {
                            "マイク"
                        },
                    );
                    shell::reading(ui, "音域", "10 バンド");
                } else if !self.endpoints.is_empty() {
                    shell::reading(ui, "音声端子", &self.endpoints.len().to_string());
                } else {
                    ui.label("—");
                }
            }
            Page::Keyboard => {
                if let Some(k) = self.keyboard {
                    shell::reading(ui, "明るさ", &format!("{}%", (k.brightness + 5) / 10));
                    shell::reading(ui, "レート", &format!("{} Hz", 125u16 << (k.rate - 1)));
                    if let Some(flag) = k.flags[1] {
                        shell::reading(ui, "Win Lock", if flag == 1 { "オン" } else { "オフ" });
                    }
                } else {
                    ui.label("—");
                }
            }
            Page::Mouse => (),
        }
    }
    pub fn receive(&mut self, ctx: &Context) {
        self.extras.macros.receive();
        self.extras.rgb.receive();
        let Some(res) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        self.pending = None;
        self.message.clear();
        match res {
            Ok(Data::Eq(eq)) => {
                self.eq = Some((eq.clone(), eq));
            }
            Ok(Data::Headset(s)) => {
                let incoming = s.levels.map(usize::from);
                for (i, draft) in self.hardware_levels.iter_mut().enumerate() {
                    let old = self.headset.map(|v| v.levels[i] as usize);
                    merge_value(draft, old, incoming[i], self.applying);
                }
                self.headset = Some(s);
            }
            Ok(Data::Audio(es)) => {
                self.levels = es
                    .iter()
                    .map(|e| {
                        let percent = |v: &audio::Endpoint| (v.level * 100.).round() as usize;
                        let current = percent(e);
                        if let Some((prev, level)) = self
                            .endpoints
                            .iter()
                            .zip(&self.levels)
                            .find(|(old, _)| old.id == e.id)
                        {
                            let mut draft = *level;
                            merge_value(&mut draft, Some(percent(prev)), current, self.applying);
                            draft
                        } else {
                            current
                        }
                    })
                    .collect();
                self.endpoints = es;
            }
            Ok(Data::Keys(table)) => {
                self.key_index = self.key_index.min(table.records().count() - 1);
                self.key_draft = table.records().nth(self.key_index).unwrap().to_vec();
                self.keys = Some(table);
            }
            Ok(Data::Keyboard(k)) => {
                if self.keyboard_tab == 1 {
                    self.start(ctx, Job::Keys(self.keys.as_ref().map_or(50, |t| t.file)));
                }
                self.keys = None;
                let brightness = |v: keyboard::Settings| usize::from((v.brightness + 5) / 10);
                merge_value(
                    &mut self.light,
                    self.keyboard.map(brightness),
                    brightness(k),
                    self.applying,
                );
                let keep_rate = self.applying && self.rate <= k.max_rate;
                merge_value(
                    &mut self.rate,
                    self.keyboard.map(|v| v.rate),
                    k.rate,
                    keep_rate,
                );
                self.keyboard = Some(k);
            }
            Err(e) => {
                self.message = e;
                match self.page {
                    Page::Audio if self.audio_tab == 0 => self.headset = None,
                    Page::Audio if self.audio_tab == 1 => self.endpoints.clear(),
                    Page::Keyboard if self.keyboard_tab == 1 && self.keyboard.is_some() => {
                        self.keys = None
                    }
                    Page::Keyboard => self.keyboard = None,
                    _ => {}
                }
            }
        }
    }
    fn eq_target(&self) -> Target {
        if self.audio_tab == 2 {
            Target::Playback
        } else {
            Target::Mic
        }
    }
    fn show_eq(&mut self, ui: &mut Ui, icons: &[TextureHandle]) -> Option<Job> {
        let target = self.eq_target();
        let (old, draft) = self.eq.as_mut()?;
        let mut job = None;
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            caption(
                ui,
                &icons[2],
                if target == Target::Playback {
                    "ヘッドセットの音質"
                } else {
                    "マイクの音質"
                },
            );
            eq_graph(ui, draft, &mut self.eq_band);
            hint(ui, "下段は周波数（Hz）、上段はゲイン（dB）です。つまみを上下にドラッグして調整できます。");
            ui.add_space(4.);
            let (mut hz, mut db) = draft.band(self.eq_band);
            let mut freq = false;
            ui.columns(2, |cols| {
                cols[0].horizontal(|ui| {
                    ui.label("中心周波数");
                    freq = ui
                        .add(DragValue::new(&mut hz).range(20..=20000).suffix(" Hz"))
                        .changed();
                });
                hint(&mut cols[0], "選んだバンドの中心となる周波数です。");
                let mut q = draft.bandwidth(self.eq_band);
                cols[1].horizontal(|ui| {
                    ui.label("帯域幅（Q）");
                    if ui
                        .add(
                            DragValue::new(&mut q)
                                .speed(1. / 32.)
                                .range((1.0 / 32.0)..=(255.0 / 32.0))
                                .fixed_decimals(3),
                        )
                        .changed()
                    {
                        draft.set_bandwidth(self.eq_band, q);
                    }
                });
                hint(&mut cols[1], "値を上げると調整する音域が狭くなります。");
            });
            ui.add_space(5.);
            let before = ((db + 6.) * 20.).round() as usize;
            let mut position = before;
            ui.horizontal(|ui| {
                ui.label(text(format!("{hz} Hz のゲイン"), 15., INK).strong());
                ui.label(text(format!("{db:+.2} dB"), 20., BLUE));
                if ui
                    .add_enabled(before != 120, pill("0 dBに戻す", true))
                    .clicked()
                {
                    position = 120;
                }
            });
            controls::slider(ui, &mut position, 240);
            if position != before || freq {
                db = position as f32 / 20. - 6.;
                draft.set_band(self.eq_band, hz, db);
            }
            hint(
                ui,
                if target == Target::Playback {
                    "上げるとヘッドセットでその音域が強く聞こえ、下げると控えめになります。"
                } else {
                    "上げるとマイクに入る声のうち、その音域が強調されます。"
                },
            );
            if ui.ctx().screen_rect().height() >= 610. {
                ui.add_space(8.);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        draft != old,
                        Control::new("EQを本体に適用", Some(Material::Coral)),
                    )
                    .clicked()
                {
                    job = Some(Job::Eq(target, Some((old.clone(), draft.clone()))));
                }
                if ui.add(pill("ゲインをすべて0 dBに", false)).clicked() {
                    for i in 0..10 {
                        draft.set_band(i, draft.band(i).0, 0.);
                    }
                }
                if ui
                    .add_enabled(draft != old, pill("編集を戻す", false))
                    .clicked()
                {
                    *draft = old.clone();
                }
            });
            hint(
                ui,
                "適用すると全10バンドを保存します。「編集を戻す」で変更を取り消せます。",
            );
        });
        job
    }
    pub fn show(&mut self, ui: &mut Ui, ctx: &Context, icons: &[TextureHandle]) {
        let (title, connection) = if self.page == Page::Audio {
            (
                "A50 X",
                if self.audio_tab == 1 {
                    "Windows"
                } else {
                    "ASTRO"
                },
            )
        } else {
            ("K70 MAX", "USB 有線")
        };
        if shell::header(ui, title, connection, self.busy(), &self.message) {
            self.select(self.page, ctx);
        }
        let mut job = None;
        ui.add_enabled_ui(!self.busy(), |ui| {
            if self.page == Page::Audio {
                strip(ui, |ui| {
                    for (i, title) in ["本体", "Windows 音量", "再生EQ", "マイクEQ"]
                        .iter()
                        .enumerate()
                    {
                        if ui.add(pill(title, self.audio_tab == i)).clicked() && self.audio_tab != i
                        {
                            self.audio_tab = i;
                            self.eq = None;
                            job = Some(match i {
                                0 => Job::Headset(None),
                                1 => Job::Audio(None),
                                _ => Job::Eq(self.eq_target(), None),
                            });
                        }
                    }
                });
            } else {
                strip(ui, |ui| {
                    for (i, label) in ["本体", "作動点", "マクロ", "キー別RGB"].iter().enumerate()
                    {
                        if ui.add(pill(label, self.keyboard_tab == i)).clicked()
                            && i != self.keyboard_tab
                        {
                            self.keyboard_tab = i;
                            if i == 1 && self.keys.is_none() && self.keyboard.is_some() {
                                job = Some(Job::Keys(keyboard::keys::TABLES[0].0));
                            }
                        }
                    }
                });
            }
            ui.add_space(6.);
            let scroll_id = if self.page == Page::Audio {
                ("audio", self.audio_tab)
            } else {
                ("keyboard", self.keyboard_tab)
            };
            ScrollArea::vertical()
                .id_salt(scroll_id)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let edit = match self.page {
                        Page::Audio => match self.audio_tab {
                            0 => self.show_headset(ui, icons),
                            1 => self.show_endpoints(ui, icons),
                            _ => self.show_eq(ui, icons),
                        },
                        Page::Keyboard => match self.keyboard_tab {
                            0 => self.show_keyboard(ui, icons),
                            1 if self.keyboard.is_some() => self.show_key_settings(ui, icons),
                            2 => {
                                self.extras.macros.show(ui);
                                None
                            }
                            3 => {
                                self.extras.rgb.show(ui);
                                None
                            }
                            _ => None,
                        },
                        Page::Mouse => None,
                    };
                    if edit.is_some() {
                        job = edit;
                    }
                    ui.add_space(8.);
                });
        });
        if let Some(job) = job {
            self.start(ctx, job);
        }
    }

    fn show_headset(&mut self, ui: &mut Ui, icons: &[TextureHandle]) -> Option<Job> {
        let s = self.headset?;
        let mut job = None;
        for (i, (f, label, help)) in [
            (
                headset::Field::Volume,
                "ヘッドセット本体音量",
                "ゲーム音と通話音をまとめて調整します。",
            ),
            (
                headset::Field::Sidetone,
                "サイドトーン",
                "自分の声がヘッドセットに返ってくる音量です。0でオフになります。",
            ),
            (
                headset::Field::Brightness,
                "ベースステーションの明るさ",
                "ベースステーションの表示ランプの明るさを調整します。",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            ui.push_id(i, |ui| {
                glass(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, &icons[0], label);
                    ui.horizontal(|ui| {
                        ui.label(text(
                            format!("{} / {}", self.hardware_levels[i], f.spec().3),
                            21.,
                            INK,
                        ));
                        if ui
                            .add_enabled(
                                self.hardware_levels[i] != s.levels[i] as usize,
                                Control::new("適用", Some(Material::Coral)),
                            )
                            .clicked()
                        {
                            job = Some(Job::Headset(Some((
                                f,
                                s.levels[i],
                                self.hardware_levels[i] as u8,
                            ))));
                        }
                    });
                    controls::slider(ui, &mut self.hardware_levels[i], f.spec().3 as usize);
                    hint(ui, help);
                })
            });
            ui.add_space(5.);
        }
        job
    }

    fn show_endpoints(&mut self, ui: &mut Ui, icons: &[TextureHandle]) -> Option<Job> {
        let mut job = None;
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
                    hint(ui, "Windows側でこの端子の音量を調整します。「ミュート」を押すと、この端子の音だけを一時的に止められます。");
                })
            });
            ui.add_space(8.);
        }
        job
    }

    fn show_keyboard(&mut self, ui: &mut Ui, icons: &[TextureHandle]) -> Option<Job> {
        let k = self.keyboard?;
        let mut job = None;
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
            hint(
                ui,
                "キーの照明の明るさです。0%で消灯し、値を上げるほど明るくなります。",
            );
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
                    job = Some(Job::Keyboard(Some(keyboard::Edit::Rate(k.rate, self.rate))));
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
            hint(ui, "キー入力をPCに報告する頻度です。高いほど報告間隔が短くなります。適用時にUSBが一度再接続されます。");
        });
        ui.add_space(12.);
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            caption(ui, &icons[1], "キー動作");
            for (i, label) in ["ラピッドトリガー", "Win Lock"].iter().enumerate() {
                if let Some(value @ 0..=1) = k.flags[i] {
                    ui.horizontal(|ui| {
                        let mut on = value == 1;
                        toggle(ui, &mut on);
                        ui.label(*label);
                        if on != (value == 1) {
                            job = Some(Job::Keyboard(Some(keyboard::Edit::Flag(
                                i, value, on as u16,
                            ))));
                        }
                    });
                    hint(
                        ui,
                        if i == 0 {
                            "キーを戻す動きで入力を解除し、押し直すと再入力できます。浅い押し戻しで連打したいときに使います。"
                        } else {
                            "選んだキーやショートカットを一時的に無効にして、ゲーム中の誤操作を防ぎます。"
                        },
                    );
                }
            }
            if let Some(mask @ 0..=15) = k.flags[2] {
                ui.label("Win Lock 中に無効にする操作");
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in ["Windows キー", "Alt + Tab", "Alt + F4", "Shift + Tab"]
                        .iter()
                        .enumerate()
                    {
                        if ui.add(pill(name, mask & (1 << i) != 0)).clicked() {
                            job = Some(Job::Keyboard(Some(keyboard::Edit::Flag(
                                2,
                                mask,
                                mask ^ (1 << i),
                            ))));
                        }
                    }
                });
                hint(ui, "選択中の操作は、Win Lockがオンの間だけ無効になります。");
            }
        });
        job
    }

    fn show_key_settings(&mut self, ui: &mut Ui, icons: &[TextureHandle]) -> Option<Job> {
        let mut job = None;
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            caption(ui, &icons[0], "キー別設定");
            strip(ui, |ui| {
                for (file, title) in keyboard::keys::TABLES {
                    if ui
                        .add(pill(
                            title,
                            self.keys.as_ref().is_some_and(|t| t.file == file),
                        ))
                        .clicked()
                    {
                        job = Some(Job::Keys(file));
                    }
                }
            });
            hint(ui, "作動点は押したと判定する深さ、リセット点は離したと判定する深さです。項目を選ぶと、キーごとの値を読み込みます。");
            if let Some(t) = &self.keys {
                ui.add_space(6.);
                ui.label(text("対象キー", 15., INK).strong());
                let prev = self.key_index;
                ComboBox::from_id_salt("keyboard-key")
                    .selected_text(keyboard::keys::key_name(self.key_draft[0]))
                    .show_ui(ui, |ui| {
                        for (i, r) in t.records().enumerate() {
                            ui.selectable_value(
                                &mut self.key_index,
                                i,
                                keyboard::keys::key_name(r[0]),
                            );
                        }
                    });
                let original = t.records().nth(self.key_index).unwrap();
                if prev != self.key_index {
                    self.key_draft = original.to_vec();
                }
                let draft = &mut self.key_draft;
                let mut enabled = draft[1] & 1 != 0;
                if ui.checkbox(&mut enabled, "このキーで有効").changed() {
                    draft[1] = (draft[1] & !1) | u8::from(enabled);
                }
                let mut mm = f32::from(draft[2]) / 10.;
                ui.scope(|ui| {
                    ui.style_mut().override_font_id = Some(FontId::proportional(19.));
                    if ui
                        .add_sized(
                            [114., 36.],
                            DragValue::new(&mut mm)
                                .speed(0.1)
                                .range(0.1..=4.0)
                                .fixed_decimals(1)
                                .suffix(" mm"),
                        )
                        .changed()
                    {
                        draft[2] = (mm * 10.).round() as u8;
                    }
                });
                let mut position = usize::from(draft[2].clamp(1, 40) - 1);
                let old_position = position;
                controls::slider(ui, &mut position, 39);
                if position != old_position {
                    draft[2] = (position + 1) as u8;
                }
                ui.horizontal(|ui| {
                    ui.label(text("浅い　0.1 mm", 13., MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(text("4.0 mm　深い", 13., MUTED));
                    });
                });
                hint(
                    ui,
                    match t.file {
                        50 => "小さい値ほど、キーを浅く押した時点で第1入力が入ります。",
                        51 => "キーをさらに押し込んだとき、第2入力が入る深さです。",
                        56 => "押し込んだキーをこの深さまで戻すと、第1入力が解除されます。",
                        _ => "押し込んだキーをこの深さまで戻すと、第2入力が解除されます。",
                    },
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            original != draft,
                            Control::new("このキーに適用", Some(Material::Coral)),
                        )
                        .clicked()
                    {
                        job = Some(Job::SaveKey(t.clone(), self.key_index, draft.clone()));
                    }
                    if ui
                        .add_enabled(original != draft, pill("編集を戻す", false))
                        .clicked()
                    {
                        draft.copy_from_slice(original);
                    }
                });
            }
        });
        job
    }
}

#[cfg(test)]
mod tests {
    use super::merge_value;
    #[test]
    fn apply_preserves_other_edits_but_reload_uses_device_values() {
        let mut draft = 65;
        merge_value(&mut draft, Some(50), 50, true);
        assert_eq!(draft, 65);
        merge_value(&mut draft, Some(50), 72, true);
        assert_eq!(draft, 72);
        draft = 65;
        merge_value(&mut draft, Some(72), 72, false);
        assert_eq!(draft, 72);
    }
}
