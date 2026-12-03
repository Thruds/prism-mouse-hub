use super::{Link, Result};
use crate::{glass, hint, pill};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};
const SIZE: usize = 255;
const BUTTONS: [&str; 5] = [
    "左ボタン",
    "右ボタン",
    "ホイールクリック",
    "サイド後方",
    "サイド前方",
];
const ACTIONS: [(&str, [u8; 4]); 16] = [
    ("左クリック", [128, 1, 0, 1]),
    ("右クリック", [128, 1, 0, 2]),
    ("中央クリック", [128, 1, 0, 4]),
    ("戻る", [128, 1, 0, 8]),
    ("進む", [128, 1, 0, 16]),
    ("次のDPI", [144, 3, 0, 0]),
    ("前のDPI", [144, 4, 0, 0]),
    ("DPIを順番に切替", [144, 5, 0, 0]),
    ("DPIシフト", [144, 7, 0, 0]),
    ("コピー", [128, 2, 1, 6]),
    ("貼り付け", [128, 2, 1, 25]),
    ("元に戻す", [128, 2, 1, 29]),
    ("再生音をミュート", [128, 3, 0, 226]),
    ("再生／一時停止", [128, 3, 0, 205]),
    ("音量を上げる", [128, 3, 0, 233]),
    ("音量を下げる", [128, 3, 0, 234]),
];
#[derive(Clone)]
struct Profile {
    wired: bool,
    sector: u8,
    enabled: Vec<u8>,
    mode: u8,
    active: u8,
    bytes: [u8; SIZE],
}
fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xffff, |mut c, b| {
        c ^= u16::from(*b) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 {
                (c << 1) ^ 0x1021
            } else {
                c << 1
            };
        }
        c
    })
}
fn read_sector(l: &Link, i: u8, n: u8) -> Result<[u8; SIZE]> {
    let mut b = [0; SIZE];
    for start in (0..SIZE).step_by(16) {
        let at = start.min(SIZE - 16);
        b[at..at + 16].copy_from_slice(&l.request(i, 5, &[0, n, 0, at as u8])?);
    }
    if b[253..] != crc(&b[..253]).to_be_bytes() {
        return Err("プロファイルのチェックサムが一致しません。読み直してください。".into());
    }
    Ok(b)
}
fn load(l: &Link, n: Option<u8>) -> Result<(u8, Profile)> {
    let i = l.feature(0x8100)?;
    let info = l.request(i, 0, &[])?;
    if info[0] != 1 || info[1] != 7 || info[7..9] != [0, 255] || info[5] < 5 {
        return Err("このマウスのプロファイル形式には対応していません。".into());
    }
    let dir = read_sector(l, i, 0)?;
    let enabled: Vec<u8> = dir[..(info[3] as usize).min(16) * 4]
        .chunks_exact(4)
        .filter(|e| e[0] == 0 && e[1] > 0 && e[1] <= info[3] && e[2] == 1)
        .map(|e| e[1])
        .collect();
    let mode = l.request(i, 2, &[])?[0];
    let current = l.request(i, 4, &[])?;
    let active = if current[0] == 0 { current[1] } else { 0 };
    let sector = n
        .or_else(|| enabled.iter().copied().find(|s| *s == active))
        .or_else(|| enabled.first().copied())
        .ok_or("有効なオンボードプロファイルがありません。")?;
    if !enabled.contains(&sector) {
        return Err("選んだプロファイルの状態が変わりました。".into());
    }
    Ok((
        i,
        Profile {
            wired: l.1 == 0xff,
            sector,
            enabled,
            mode,
            active,
            bytes: read_sector(l, i, sector)?,
        },
    ))
}
fn key_name(id: u8) -> String {
    match id {
        135..=139 => crate::keyboard::keys::key_name(id - 20),
        _ => crate::keyboard::keys::key_name(id),
    }
}
fn buttons(bytes: &[u8; SIZE]) -> [[u8; 4]; 5] {
    std::array::from_fn(|i| bytes[48 + i * 4..52 + i * 4].try_into().unwrap())
}
fn edited(old: &[u8; SIZE], actions: &[[u8; 4]; 5]) -> Result<[u8; SIZE]> {
    if !actions.contains(&ACTIONS[0].1) {
        return Err("左クリックを少なくとも1個のボタンに割り当ててください。".into());
    }
    let mut b = *old;
    for (i, a) in actions.iter().enumerate() {
        b[48 + i * 4..52 + i * 4].copy_from_slice(a);
    }
    let checksum = crc(&b[..253]).to_be_bytes();
    b[253..].copy_from_slice(&checksum);
    Ok(b)
}
fn write(l: &Link, i: u8, n: u8, b: &[u8; SIZE]) -> Result<()> {
    l.exchange(i, 6, &[0, n, 0, 0, 0, 255])?;
    for chunk in b.chunks(16) {
        let mut packet = [255; 16];
        packet[..chunk.len()].copy_from_slice(chunk);
        l.exchange(i, 7, &packet)?;
    }
    let commit = l.exchange(i, 8, &[]);
    let actual = read_sector(l, i, n)?;
    if &actual != b {
        commit?;
        return Err("書き込み後のプロファイルが一致しません。読み直してください。".into());
    }
    Ok(())
}
pub(super) fn set_active_rate(l: &Link, old: u8, new: u8) -> Result<()> {
    let (i, p) = load(l, None)?;
    let offset = usize::from(p.wired);
    if p.mode != 1 || p.sector != p.active || p.bytes[offset] != old {
        return Err("使用中の本体プロファイルが変わりました。再読み込みしてください。".into());
    }
    if old == new {
        return Ok(());
    }
    let mut bytes = p.bytes;
    bytes[offset] = new;
    let checksum = crc(&bytes[..SIZE - 2]).to_be_bytes();
    bytes[SIZE - 2..].copy_from_slice(&checksum);
    write(l, i, p.sector, &bytes)?;
    if l.request(i, 4, &[])?[..2] != [0, p.sector] || l.request(i, 2, &[])?[0] != 1 {
        return Err(
            "保存中にプロファイルが切り替わりました。現在の設定を読み直してください。".into(),
        );
    }
    l.exchange(i, 3, &[0, p.sector])?;
    Ok(())
}
enum Job {
    Read(Option<u8>),
    Save(Profile, [[u8; 4]; 5]),
    Activate(Profile),
    Host(Profile),
}
fn execute(job: Job) -> Result<Profile> {
    let l = Link::open()?;
    let (old, actions, mode) = match job {
        Job::Read(n) => return load(&l, n).map(|v| v.1),
        Job::Save(p, a) => (p, Some(a), None),
        Job::Activate(p) => (p, None, Some(1)),
        Job::Host(p) => (p, None, Some(2)),
    };
    let (i, p) = load(&l, Some(old.sector))?;
    if p.bytes != old.bytes || p.wired != old.wired || p.mode != old.mode || p.active != old.active
    {
        return Err("接続またはプロファイルが変わりました。読み直してください。".into());
    }
    if let Some(actions) = actions {
        let b = edited(&p.bytes, &actions)?;
        if b != p.bytes {
            write(&l, i, p.sector, &b)?;
        }
        if p.mode == 1 && p.active == p.sector {
            l.exchange(i, 3, &[0, p.sector])?;
        }
    }
    if let Some(mode) = mode {
        if p.mode != mode {
            l.exchange(i, 1, &[mode])?;
        }
        if mode == 1 {
            if let Err(e) = l.exchange(i, 3, &[0, p.sector]) {
                if p.mode != 1 {
                    l.exchange(i, 1, &[p.mode])?;
                }
                return Err(e);
            }
        }
    }
    let (_, after) = load(&l, Some(p.sector))?;
    if mode.is_some_and(|m| after.mode != m || (m == 1 && after.active != p.sector)) {
        return Err("プロファイルの切り替えを確認できません。".into());
    }
    Ok(after)
}
#[derive(Default)]
pub struct Panel {
    state: Option<Profile>,
    draft: [[u8; 4]; 5],
    pending: Option<Receiver<Result<Profile>>>,
    message: String,
    opened: bool,
}
impl Panel {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, ui: &egui::Ui, job: Job) {
        let (tx, rx) = mpsc::channel();
        let ctx = ui.ctx().clone();
        self.pending = Some(rx);
        self.message = "マウスと通信中…".into();
        std::thread::spawn(move || {
            let _ = tx.send(execute(job));
            ctx.request_repaint();
        });
    }
    pub fn reset(&mut self) {
        self.opened = false;
        self.state = None;
    }
    pub fn receive(&mut self) {
        if let Some(result) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            match result {
                Ok(p) => {
                    self.draft = buttons(&p.bytes);
                    self.state = Some(p);
                    self.message = "本体の保存内容を確認しました。".into();
                }
                Err(e) => {
                    self.state = None;
                    self.message = e;
                }
            }
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if ui.is_enabled() && !self.opened && self.pending.is_none() {
            self.opened = true;
            self.start(ui, Job::Read(None));
        }
        let mut job = None;
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading("ボタン割り当て");
            ui.add_enabled_ui(self.pending.is_none(),|ui|{
                if ui.add(pill("本体から読み直す",false)).clicked(){job=Some(Job::Read(self.state.as_ref().map(|p|p.sector)));}
                hint(ui,"マウスに保存された割り当てを読み込みます。編集中の変更は読み込み直すと取り消されます。");
                let Some(p)=&self.state else{return};
                ui.horizontal_wrapped(|ui|{for &n in &p.enabled{
                    if ui.add(pill(&format!("プロファイル {n}"),n==p.sector)).clicked()&&n!=p.sector{job=Some(Job::Read(Some(n)));}
                }});
                hint(ui,"編集する保存先を選びます。使用中のプロファイルは「このプロファイルを使う」で切り替えます。");
                for (i,label) in BUTTONS.iter().enumerate(){
                    let action=&mut self.draft[i];
                    ui.push_id(i,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.add_sized([115.,28.],egui::Label::new(*label));
                            let current=ACTIONS.iter().find(|v|v.1==*action).map_or(
                                if action[..2]==[128,2] {"キーボードのキー"} else {"カスタム割り当て"}, |v|v.0
                            );
                            egui::ComboBox::from_id_salt("binding").selected_text(current).show_ui(ui,|ui|{
                                for (name,raw) in ACTIONS {ui.selectable_value(action,raw,name);}
                                if ui.selectable_label(action[..2]==[128,2],"キーボードのキーを指定…").clicked(){
                                    if action[..2]!=[128,2] {*action=[128,2,0,4];}
                                }
                            });
                        });
                        if action[..2]==[128,2] {
                            ui.horizontal_wrapped(|ui|{
                                egui::ComboBox::from_id_salt("key").selected_text(key_name(action[3])).show_ui(ui,|ui|{
                                    for id in (4..=101).chain(135..=139) {ui.selectable_value(&mut action[3],id,key_name(id));}
                                });
                                for (mask,name) in [(1,"Ctrl"),(2,"Shift"),(4,"Alt"),(8,"Win")]{
                                    let mut checked=action[2]&mask!=0;
                                    if ui.checkbox(&mut checked,name).changed(){if checked {action[2]|=mask;}else{action[2]&=!mask;}}
                                }
                            });
                            hint(ui,"ボタンを押すと、選んだキーとチェックした修飾キーを一緒に入力します。");
                        } else {
                            hint(ui,match i {
                                0=>"通常は項目の選択やドラッグに使うボタンです。",
                                1=>"通常はメニューを開くボタンです。",
                                2=>"ホイールを下に押し込んだときの操作です。",
                                3=>"親指側の後方ボタンです。「戻る」でひとつ前のページに移動します。",
                                _=>"親指側の前方ボタンです。「進む」で戻る前のページに移動します。",
                            });
                        }
                    });
                }
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(self.draft!=buttons(&p.bytes),pill("マウスに保存",true)).clicked(){job=Some(Job::Save(p.clone(),self.draft));}
                    if ui.add_enabled(p.mode!=1||p.active!=p.sector,pill("このプロファイルを使う",false)).clicked(){job=Some(Job::Activate(p.clone()));}
                    if ui.add_enabled(p.mode!=2,pill("ホストモードに戻す",false)).clicked(){job=Some(Job::Host(p.clone()));}
                });
                hint(ui,"「マウスに保存」で割り当てを書き込みます。「このプロファイルを使う」でボタンとDPIなどの保存値が一緒に有効になります。ホストモードではPC側の設定を使います。");
                ui.label(if p.mode==1{format!("使用中：オンボードプロファイル {}",p.active)}else{"使用中：ホストモード".into()});
            });
            ui.label(&self.message);
        });
        if let Some(job) = job {
            self.start(ui, job);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checksum_and_patch() {
        assert_eq!(crc(b"123456789"), 0x29b1);
        let mut b = [0xaa; SIZE];
        b[48..52].copy_from_slice(&ACTIONS[0].1);
        let mut a = buttons(&b);
        a[4] = ACTIONS[9].1;
        let n = edited(&b, &a).unwrap();
        assert_eq!(&n[..64], &b[..64]);
        assert_eq!(&n[68..253], &b[68..253]);
    }
    #[test]
    #[ignore = "temporary side button change in an unused, disabled profile; restores the original bytes"]
    fn binding_roundtrip() {
        let l = Link::open().unwrap();
        let (i, p) = load(&l, None).unwrap();
        let dir = read_sector(&l, i, 0).unwrap();
        let n = dir[..20]
            .chunks_exact(4)
            .find(|e| e[0] == 0 && e[1] != p.active && e[2] == 0)
            .unwrap()[1];
        let old = read_sector(&l, i, n).unwrap();
        let mut a = buttons(&old);
        a[4] = if a[4] == ACTIONS[9].1 {
            ACTIONS[10].1
        } else {
            ACTIONS[9].1
        };
        let b = edited(&old, &a).unwrap();
        let changed = write(&l, i, n, &b);
        let restore = write(&l, i, n, &old);
        restore.unwrap();
        assert_eq!(read_sector(&l, i, n).unwrap(), old);
        changed.unwrap();
    }
}
