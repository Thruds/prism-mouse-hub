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
    Audio(Vec<audio::Endpoint>, Result<headset::Status, String>),
    Headset(headset::Status),
    Keyboard(keyboard::Settings),
}
enum Job {
    Eq(Target, Option<(Equalizer, Equalizer)>),
    Keys(u8),
    SaveKey(keyboard::keys::Table, usize, Vec<u8>),
    Headset(headset::Field, u8, u8),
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
    headset: Option<headset::Status>,
    hardware_levels: [usize; 3],
    headset_error: String,
    audio_tab: usize,
    keyboard_extras: bool,
    extras: crate::k70extras::K70Extras,
    eq: Option<(Equalizer, Equalizer)>,
    eq_band: usize,
    keys: Option<keyboard::keys::Table>,
    key_index: usize,
    key_draft: Vec<u8>,
}
impl Devices {
    pub fn open_eq(&mut self, ctx: &Context) {
        self.audio_tab = 2;
        self.select(Page::Audio, ctx);
    }
    pub fn open_keyboard_extras(&mut self, ctx: &Context, macros: bool) {
        self.keyboard_extras = true;
        self.extras.select_macros(macros);
        self.select(Page::Keyboard, ctx);
    }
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
                Job::Eq(t, e) => headset::eq::access(t, e).map(Data::Eq),
                Job::Keys(file) => keyboard::keys::load(file).map(Data::Keys),
                Job::SaveKey(table, index, record) => {
                    keyboard::keys::save(table, index, record).map(Data::Keys)
                }
                Job::Headset(f, old, new) => {
                    headset::access(Some((f, old, new))).map(Data::Headset)
                }
                Job::Audio(edit) => audio::access(edit)
                    .map(|v| Data::Audio(v, headset::access(None)))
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
            Ok(Data::Eq(eq)) => {
                self.eq = Some((eq.clone(), eq));
            }
            Ok(Data::Headset(s)) => {
                self.hardware_levels = s.levels.map(usize::from);
                self.headset = Some(s);
                self.headset_error.clear();
            }
            Ok(Data::Audio(es, hw)) => {
                match hw {
                    Ok(s) => {
                        self.hardware_levels = s.levels.map(usize::from);
                        self.headset = Some(s);
                        self.headset_error.clear();
                    }
                    Err(e) => {
                        self.headset = None;
                        self.headset_error = e;
                    }
                }

                self.levels = es
                    .iter()
                    .map(|e| (e.level * 100.).round() as usize)
                    .collect();
                self.endpoints = es;
            }
            Ok(Data::Keys(table)) => {
                self.key_index = self.key_index.min(table.records().count() - 1);
                self.key_draft = table.records().nth(self.key_index).unwrap().to_vec();
                self.keys = Some(table);
            }
            Ok(Data::Keyboard(k)) => {
                self.keys = None;
                self.light = (k.brightness as f32 / 10.).round() as usize;
                self.rate = k.rate;
                self.keyboard = Some(k);
            }
            Err(e) => {
                self.message = e;
                self.headset = None;
                self.endpoints.clear();
                self.keyboard = None;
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
            ui.horizontal_wrapped(|ui| {
                for i in 0..10 {
                    let (hz, _) = draft.band(i);
                    if ui
                        .add(pill(&format!("{hz} Hz"), self.eq_band == i))
                        .clicked()
                    {
                        self.eq_band = i;
                    }
                }
            });
            hint(
                ui,
                "調整する音域を選びます。低い周波数は低音、高い周波数は高音に対応します。",
            );
            ui.add_space(8.);
            let (mut hz, mut db) = draft.band(self.eq_band);
            ui.label("中心周波数");
            let freq = ui
                .add(DragValue::new(&mut hz).range(20..=20000).suffix(" Hz"))
                .changed();
            hint(ui, "このバンドで強めたり弱めたりする音の中心を指定します。");
            ui.add_space(8.);
            ui.label("帯域幅（Q）");
            let mut q = draft.bandwidth(self.eq_band);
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
            hint(
                ui,
                "Qを上げると中心周波数の近くだけに効き、下げると広い音域に効きます。",
            );
            ui.add_space(8.);
            ui.label("ゲイン");
            let before = ((db + 6.) * 20.).round() as usize;
            let mut position = before;
            ui.label(text(format!("{db:+.2} dB"), 24., INK));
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
            ui.add_space(8.);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(draft != old, pill("EQを本体に適用", true))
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
            hint(ui, "0 dBにすると各音域の強調がなくなります。「適用」で本体に保存し、「編集を戻す」で適用前の変更を取り消せます。");
        });
        job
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
                strip(ui, |ui| {
                    for (i, title) in ["本体", "Windows 音量", "再生EQ", "マイクEQ"].iter().enumerate() {
                        if ui.add(pill(title, self.audio_tab == i)).clicked() && self.audio_tab!=i {
                            self.audio_tab = i;
                            self.eq=None;
                            job=Some(if i>=2 {Job::Eq(self.eq_target(),None)} else {Job::Audio(None)});
                        }
                    }
                });
                ui.add_space(10.);
                if self.audio_tab >= 2 {
                    if let Some(change)=self.show_eq(ui, icons){job=Some(change);}
                    return;
                }
                if self.audio_tab == 0 {
                    if let Some(s) = self.headset {
                        ui.label(format!(
                            "バッテリー  {}%　　　Game / Voice バランス  {} / 12",
                            s.battery, s.mix
                        ));
                        hint(ui, "バッテリーは残量、バランスはゲーム音と通話音の配分です。どちらも読み込み時の本体の値です。");
                        for (i, (f, label, help)) in [
                            (headset::Field::Volume, "ヘッドセット本体音量", "ヘッドセットで聞こえる音全体の大きさです。値を上げると音が大きくなります。"),
                            (headset::Field::Sidetone, "サイドトーン", "マイクが拾った自分の声をヘッドセットに返す音量です。0にすると自分の声が返らなくなります。"),
                            (headset::Field::Brightness, "ベースステーションの明るさ", "ベースステーションの表示ランプの明るさです。値を下げると表示が暗くなります。"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            ui.push_id(i, |ui| {
                                glass(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    caption(ui, &icons[0], label);
                                    ui.horizontal(|ui| {
                                        ui.label(format!(
                                            "{} / {}",
                                            self.hardware_levels[i],
                                            f.spec().3
                                        ));
                                        if ui
                                            .add_enabled(
                                                self.hardware_levels[i] != s.levels[i] as usize,
                                                pill("適用", true),
                                            )
                                            .clicked()
                                        {
                                            job = Some(Job::Headset(
                                                f,
                                                s.levels[i],
                                                self.hardware_levels[i] as u8,
                                            ));
                                        }
                                    });
                                    controls::slider(
                                        ui,
                                        &mut self.hardware_levels[i],
                                        f.spec().3 as usize,
                                    );
                                    hint(ui, help);
                                })
                            });
                            ui.add_space(5.);
                        }
                    } else {
                        ui.label(&self.headset_error);
                    }
                    return;
                }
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
            } else if let Some(k) = self.keyboard {
                strip(ui,|ui|{
                    for (extended,title) in [(false,"本体・作動点"),(true,"マクロ・キー別RGB")] {
                        if ui.add(pill(title,self.keyboard_extras==extended)).clicked(){self.keyboard_extras=extended;}
                    }
                });
                ui.add_space(10.);
                if self.keyboard_extras {self.extras.show(ui);return;}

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
                    hint(ui, "キーの照明の明るさです。0%で消灯し、値を上げるほど明るくなります。");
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
                            hint(ui, if i == 0 { "キーを戻す動きで入力を解除し、押し直すと再入力できます。浅い押し戻しで連打したいときに使います。" } else { "選んだキーやショートカットを一時的に無効にして、ゲーム中の誤操作を防ぎます。" });
                        }
                    }
                    if let Some(mask @ 0..=15) = k.flags[2] {
                        ui.label("Win Lock 中に無効にする操作");
                        ui.horizontal_wrapped(|ui| {
                            for (i, name) in
                                ["Windows キー", "Alt + Tab", "Alt + F4", "Shift + Tab"]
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
                ui.add_space(10.);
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
                        if ui.add(DragValue::new(&mut mm).speed(0.1).range(0.1..=4.0).fixed_decimals(1).suffix(" mm")).changed() {
                            draft[2] = (mm * 10.).round() as u8;
                        }
                        hint(ui, match t.file {
                            50 => "小さい値ほど、キーを浅く押した時点で第1入力が入ります。",
                            51 => "キーをさらに押し込んだとき、第2入力が入る深さです。",
                            56 => "押し込んだキーをこの深さまで戻すと、第1入力が解除されます。",
                            _ => "押し込んだキーをこの深さまで戻すと、第2入力が解除されます。",
                        });
                        if ui
                            .add_enabled(original != draft, pill("このキーに適用", true))
                            .clicked()
                        {
                            job = Some(Job::SaveKey(t.clone(), self.key_index, draft.clone()));
                        }
                    }
                });
            }
        });
        if let Some(job) = job {
            self.start(ctx, job);
        }
    }
}
