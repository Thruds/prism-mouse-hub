use crate::{glass, hint, pill};
use eframe::egui::{self, Color32, RichText};
use hidapi::HidDevice;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub struct KeyDef {
    pub label: &'static str,
    pub scan: u16,
    pub led: u8,
    row: u8,
}
impl KeyDef {
    const fn new(label: &'static str, scan: u16, led: u8, row: u8) -> Self {
        Self {
            label,
            scan,
            led,
            row,
        }
    }
}
// Bragi lamp indices, K70 MAX Japanese layout. Space and logo span multiple LEDs.
pub static KEYS: &[KeyDef] = &[
    KeyDef::new("プロファイル", 0x000, 128, 0),
    KeyDef::new("輝度", 0x000, 113, 0),
    KeyDef::new("ロック", 0x000, 114, 0),
    KeyDef::new("ロゴ", 0x000, 137, 0),
    KeyDef::new("消音", 0x120, 102, 0),
    KeyDef::new("停止", 0x124, 123, 0),
    KeyDef::new("前へ", 0x110, 126, 0),
    KeyDef::new("再生", 0x122, 124, 0),
    KeyDef::new("次へ", 0x119, 125, 0),
    KeyDef::new("Esc", 0x001, 41, 1),
    KeyDef::new("F1", 0x03b, 58, 1),
    KeyDef::new("F2", 0x03c, 59, 1),
    KeyDef::new("F3", 0x03d, 60, 1),
    KeyDef::new("F4", 0x03e, 61, 1),
    KeyDef::new("F5", 0x03f, 62, 1),
    KeyDef::new("F6", 0x040, 63, 1),
    KeyDef::new("F7", 0x041, 64, 1),
    KeyDef::new("F8", 0x042, 65, 1),
    KeyDef::new("F9", 0x043, 66, 1),
    KeyDef::new("F10", 0x044, 67, 1),
    KeyDef::new("F11", 0x057, 68, 1),
    KeyDef::new("F12", 0x058, 69, 1),
    KeyDef::new("PrtSc", 0x137, 70, 1),
    KeyDef::new("ScrLk", 0x046, 71, 1),
    KeyDef::new("Pause", 0x000, 72, 1),
    KeyDef::new("半角／全角", 0x029, 53, 2),
    KeyDef::new("1", 0x002, 30, 2),
    KeyDef::new("2", 0x003, 31, 2),
    KeyDef::new("3", 0x004, 32, 2),
    KeyDef::new("4", 0x005, 33, 2),
    KeyDef::new("5", 0x006, 34, 2),
    KeyDef::new("6", 0x007, 35, 2),
    KeyDef::new("7", 0x008, 36, 2),
    KeyDef::new("8", 0x009, 37, 2),
    KeyDef::new("9", 0x00a, 38, 2),
    KeyDef::new("0", 0x00b, 39, 2),
    KeyDef::new("−", 0x00c, 45, 2),
    KeyDef::new("^", 0x00d, 46, 2),
    KeyDef::new("￥", 0x07d, 117, 2),
    KeyDef::new("Backspace", 0x00e, 42, 2),
    KeyDef::new("Ins", 0x152, 73, 2),
    KeyDef::new("Home", 0x147, 74, 2),
    KeyDef::new("PgUp", 0x149, 75, 2),
    KeyDef::new("Num", 0x045, 83, 2),
    KeyDef::new("÷", 0x135, 84, 2),
    KeyDef::new("×", 0x037, 85, 2),
    KeyDef::new("Num −", 0x04a, 86, 2),
    KeyDef::new("Tab", 0x00f, 43, 3),
    KeyDef::new("Q", 0x010, 20, 3),
    KeyDef::new("W", 0x011, 26, 3),
    KeyDef::new("E", 0x012, 8, 3),
    KeyDef::new("R", 0x013, 21, 3),
    KeyDef::new("T", 0x014, 23, 3),
    KeyDef::new("Y", 0x015, 28, 3),
    KeyDef::new("U", 0x016, 24, 3),
    KeyDef::new("I", 0x017, 12, 3),
    KeyDef::new("O", 0x018, 18, 3),
    KeyDef::new("P", 0x019, 19, 3),
    KeyDef::new("@", 0x01a, 47, 3),
    KeyDef::new("[", 0x01b, 48, 3),
    KeyDef::new("Enter", 0x01c, 40, 3),
    KeyDef::new("Del", 0x153, 76, 3),
    KeyDef::new("End", 0x14f, 77, 3),
    KeyDef::new("PgDn", 0x151, 78, 3),
    KeyDef::new("Num 7", 0x047, 95, 3),
    KeyDef::new("Num 8", 0x048, 96, 3),
    KeyDef::new("Num 9", 0x049, 97, 3),
    KeyDef::new("Num +", 0x04e, 87, 3),
    KeyDef::new("Caps", 0x03a, 57, 4),
    KeyDef::new("A", 0x01e, 4, 4),
    KeyDef::new("S", 0x01f, 22, 4),
    KeyDef::new("D", 0x020, 7, 4),
    KeyDef::new("F", 0x021, 9, 4),
    KeyDef::new("G", 0x022, 10, 4),
    KeyDef::new("H", 0x023, 11, 4),
    KeyDef::new("J", 0x024, 13, 4),
    KeyDef::new("K", 0x025, 14, 4),
    KeyDef::new("L", 0x026, 15, 4),
    KeyDef::new(";", 0x027, 51, 4),
    KeyDef::new(":", 0x028, 52, 4),
    KeyDef::new("]", 0x02b, 50, 4),
    KeyDef::new("Num 4", 0x04b, 92, 4),
    KeyDef::new("Num 5", 0x04c, 93, 4),
    KeyDef::new("Num 6", 0x04d, 94, 4),
    KeyDef::new("左Shift", 0x02a, 106, 5),
    KeyDef::new("Z", 0x02c, 29, 5),
    KeyDef::new("X", 0x02d, 27, 5),
    KeyDef::new("C", 0x02e, 6, 5),
    KeyDef::new("V", 0x02f, 25, 5),
    KeyDef::new("B", 0x030, 5, 5),
    KeyDef::new("N", 0x031, 17, 5),
    KeyDef::new("M", 0x032, 16, 5),
    KeyDef::new(",", 0x033, 54, 5),
    KeyDef::new(".", 0x034, 55, 5),
    KeyDef::new("/", 0x035, 56, 5),
    KeyDef::new("ろ", 0x073, 115, 5),
    KeyDef::new("右Shift", 0x036, 110, 5),
    KeyDef::new("↑", 0x148, 82, 5),
    KeyDef::new("Num 1", 0x04f, 89, 5),
    KeyDef::new("Num 2", 0x050, 90, 5),
    KeyDef::new("Num 3", 0x051, 91, 5),
    KeyDef::new("Num Enter", 0x11c, 88, 5),
    KeyDef::new("左Ctrl", 0x01d, 105, 6),
    KeyDef::new("Win", 0x15b, 108, 6),
    KeyDef::new("Alt", 0x038, 107, 6),
    KeyDef::new("無変換", 0x07b, 119, 6),
    KeyDef::new("Space", 0x039, 44, 6),
    KeyDef::new("変換", 0x079, 118, 6),
    KeyDef::new("かな", 0x070, 116, 6),
    KeyDef::new("Fn", 0x000, 122, 6),
    KeyDef::new("メニュー", 0x15d, 101, 6),
    KeyDef::new("右Ctrl", 0x11d, 109, 6),
    KeyDef::new("←", 0x14b, 80, 6),
    KeyDef::new("↓", 0x150, 81, 6),
    KeyDef::new("→", 0x14d, 79, 6),
    KeyDef::new("Num 0", 0x052, 98, 6),
    KeyDef::new("Num .", 0x053, 99, 6),
];
const BUFFER_SIZE: usize = 428;
const HANDLE: u8 = 3;
type Result<T> = std::result::Result<T, String>;
type Palette = [[u8; 3]; 142];

fn config_path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("設定フォルダーが見つかりません。")?)
            .join("Prism Hub")
            .join("k70-jis.rgb"),
    )
}
fn load() -> Palette {
    let mut colors = [[236, 243, 247]; 142];
    if let Some(bytes) = config_path()
        .ok()
        .and_then(|p| std::fs::read(p).ok())
        .filter(|v| v.len() == 426)
    {
        for (c, b) in colors.iter_mut().zip(bytes.chunks_exact(3)) {
            c.copy_from_slice(b);
        }
    }
    colors
}
fn remember(colors: &Palette) -> Result<()> {
    let path = config_path()?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, colors.concat()).map_err(|e| e.to_string())?;
    std::fs::rename(tmp, path).map_err(|e| e.to_string())
}
fn packet(d: &HidDevice, op: u8, payload: &[u8]) -> Result<()> {
    let mut buf = [0u8; 129];
    buf[1..3].copy_from_slice(&[8, op]);
    buf[3..3 + payload.len()].copy_from_slice(payload);
    if d.write(&buf).map_err(|e| e.to_string())? != buf.len() {
        return Err("RGBの送信が途中で止まりました。".into());
    }
    let end = Instant::now() + Duration::from_millis(700);
    while Instant::now() < end {
        let mut r = [0u8; 128];
        let n = d.read_timeout(&mut r, 100).map_err(|e| e.to_string())?;
        if n < 3 || !matches!(r[0], 0 | 8) || r[1] != op {
            continue;
        }
        if r[2] != 0 {
            return Err(format!(
                "K70 MAXがRGBの操作を受け付けませんでした（{}）。",
                r[2]
            ));
        }
        return Ok(());
    }
    Err("K70 MAXからRGBの応答がありません。".into())
}
fn frames(colors: &Palette) -> Vec<u8> {
    let mut out = vec![0; 6 + BUFFER_SIZE];
    out[..2].copy_from_slice(&(BUFFER_SIZE as u16).to_le_bytes());
    out[4..6].copy_from_slice(&[0x12, 0]);
    for k in KEYS {
        let i = usize::from(k.led);
        let c = colors[i];
        out[6 + i * 3..9 + i * 3].copy_from_slice(&c);
        let more: &[usize] = match k.led {
            44 => &[140, 141],
            137 => &[138],
            _ => &[],
        };
        for &j in more {
            out[6 + j * 3..9 + j * 3].copy_from_slice(&c);
        }
    }
    out
}
fn stream(d: &HidDevice, colors: &Palette) -> Result<()> {
    packet(d, 13, &[HANDLE, 0x22, 0])?;
    let result = (|| {
        for (idx, chunk) in frames(colors).chunks(125).enumerate() {
            let mut body = vec![HANDLE];
            body.extend_from_slice(chunk);
            packet(d, if idx == 0 { 6 } else { 7 }, &body)?;
        }
        Ok(())
    })();
    let close = packet(d, 5, &[1, HANDLE]);
    result.and(close)
}
fn apply(colors: &Palette) -> Result<()> {
    let d = crate::keyboard::open()?;
    let old = crate::keyboard::request(&d, 2, 3, 0)?;
    if !matches!(old, 1 | 2) {
        return Err("未対応の照明モードです。".into());
    }
    if old != 2 {
        crate::keyboard::request(&d, 1, 3, 2)?;
    }
    if let Err(e) = stream(&d, colors) {
        if old == 1 {
            crate::keyboard::request(&d, 1, 3, old)?;
        }
        return Err(e);
    }
    remember(colors).map_err(|e| format!("配色を送信しました。PCへの保存に失敗しました。{e}"))
}
pub struct RgbPanel {
    colors: Palette,
    saved: Palette,
    copied: Option<[u8; 3]>,
    selected: usize,
    pending: Option<Receiver<Result<()>>>,
    message: String,
}
impl RgbPanel {
    pub fn new() -> Self {
        let colors = load();
        Self {
            colors,
            saved: colors,
            copied: None,
            selected: KEYS.iter().position(|k| k.led == 4).unwrap(),
            pending: None,
            message: String::new(),
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn receive(&mut self) {
        if let Some(result) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            if result.is_ok() {
                self.saved = load();
            }
            self.message = result.map_or_else(|e| e, |()| "キーボードに反映しました。".into());
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading("キー別RGB");
            hint(
                ui,
                "色を変えるキーを選びます。右端のキーが見えないときは横にスクロールしてください。",
            );
            ui.spacing_mut().scroll.floating = false;
            egui::ScrollArea::horizontal()
                .id_salt("rgb-keyboard")
                .show(ui, |ui| {
                    for row in 0..7 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(3., 3.);
                            ui.spacing_mut().button_padding = egui::vec2(4., 3.);
                            for (index, k) in KEYS.iter().enumerate().filter(|(_, k)| k.row == row)
                            {
                                let [r, g, b] = self.colors[usize::from(k.led)];
                                let dark =
                                    u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114
                                        < 130000;
                                let mut key = egui::Button::new(
                                    RichText::new(k.label).size(12.).color(if dark {
                                        Color32::WHITE
                                    } else {
                                        Color32::BLACK
                                    }),
                                )
                                .fill(Color32::from_rgb(r, g, b))
                                .min_size(egui::vec2(26., 27.))
                                .corner_radius(6.);
                                if self.selected == index {
                                    key = key.stroke(egui::Stroke::new(2., crate::BLUE));
                                }
                                if ui.add(key).clicked() {
                                    self.selected = index;
                                }
                            }
                        });
                    }
                });
            let k = &KEYS[self.selected];
            let color = &mut self.colors[usize::from(k.led)];
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} の色", k.label));
                ui.color_edit_button_srgb(color);
                ui.monospace(format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2]));
                if ui.add(pill("色をコピー", true)).clicked() {
                    self.copied = Some(*color);
                }
                if ui
                    .add_enabled(self.copied.is_some(), pill("色を貼り付け", true))
                    .clicked()
                {
                    if let Some(c) = self.copied {
                        *color = c;
                    }
                }
            });
            hint(
                ui,
                "色見本から選ぶか、別のキーからコピーした色を貼り付けます。黒で消灯します。",
            );
            let selected_color = *color;
            ui.horizontal_wrapped(|ui| {
                if ui.add(pill("全キーを選択中の色に", false)).clicked() {
                    self.colors = [selected_color; 142];
                }
                if ui
                    .add_enabled(self.colors != self.saved, pill("編集を戻す", false))
                    .clicked()
                {
                    self.colors = self.saved;
                }
            });
            hint(ui, "「編集を戻す」で、最後にPCへ保存した配色に戻せます。");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(crate::Control::new(
                            "キーボードに適用",
                            Some(crate::Material::Coral),
                        ))
                        .clicked()
                    {
                        let (tx, rx) = mpsc::channel();
                        self.pending = Some(rx);
                        let ctx = ui.ctx().clone();
                        let colors = self.colors;
                        self.message = "配色を送信中…".into();
                        std::thread::spawn(move || {
                            let _ = tx.send(apply(&colors));
                            ctx.request_repaint();
                        });
                    }
                    if ui.add(pill("本体の照明に戻す", false)).clicked() {
                        let (tx, rx) = mpsc::channel();
                        self.pending = Some(rx);
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let _ =
                                tx.send(crate::keyboard::open().and_then(|d| {
                                    crate::keyboard::request(&d, 1, 3, 1).map(|_| ())
                                }));
                            ctx.request_repaint();
                        });
                    }
                });
            });
            hint(ui,"適用すると表示中の配色全体をUSBで送り、次回の編集用にこのPCにも保存します。「本体の照明に戻す」でオンボード照明に切り替わります。");
            ui.label(&self.message);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn k70_jis_frame_maps_keys_and_secondary_space_leds() {
        let mut p = [[0; 3]; 142];
        p[4] = [11, 22, 33];
        p[44] = [1, 2, 3];
        p[119] = [5, 6, 7];
        let f = frames(&p);
        assert_eq!(f.len(), 434);
        assert_eq!(&f[..6], &[172, 1, 0, 0, 18, 0]);
        assert_eq!(&f[18..21], &p[4]);
        assert_eq!(&f[6 + 119 * 3..9 + 119 * 3], &p[119]);
        for i in [44, 140, 141] {
            assert_eq!(&f[6 + i * 3..9 + i * 3], &p[44]);
        }
        assert_eq!(
            f.chunks(125).map(|b| b.len()).collect::<Vec<_>>(),
            [125, 125, 125, 59]
        );
    }
}
