use super::{open, request, Result};
use hidapi::HidDevice;
use std::time::{Duration, Instant};

pub const TABLES: [(u8, &str); 4] = [
    (50, "第1作動点"),
    (51, "第2作動点"),
    (56, "第1リセット点"),
    (57, "第2リセット点"),
];
#[derive(Clone)]
pub struct Table {
    pub file: u8,
    pub profile: u16,
    bytes: Vec<u8>,
}
impl Table {
    pub fn records(&self) -> impl Iterator<Item = &[u8]> {
        let stride = 3;
        self.bytes[3..3 + self.bytes[2] as usize * stride].chunks_exact(stride)
    }
}
pub(crate) fn packet(d: &HidDevice, op: u8, p: &[u8]) -> Result<Vec<u8>> {
    let mut out = [0; 129];
    out[1..3].copy_from_slice(&[8, op]);
    out[3..3 + p.len()].copy_from_slice(p);
    d.write(&out).map_err(|e| e.to_string())?;
    let until = Instant::now() + Duration::from_millis(700);
    while Instant::now() < until {
        let mut reply = [0; 128];
        let n = d.read_timeout(&mut reply, 100).map_err(|e| e.to_string())?;
        if n < 3 || reply[1] != op {
            continue;
        }
        if reply[2] != 0 {
            return Err(format!(
                "K70 MAX のキー設定を開けません（{:02X}）。",
                reply[2]
            ));
        }
        return Ok(reply[3..n].to_vec());
    }
    Err("K70 MAX からキー設定の応答がありません。".into())
}
struct File<'a>(&'a HidDevice);
impl Drop for File<'_> {
    fn drop(&mut self) {
        let _ = packet(self.0, 5, &[1, 1]);
    }
}
fn file(d: &HidDevice, id: u8) -> Result<File<'_>> {
    if !TABLES.iter().any(|(n, _)| *n == id) {
        return Err("対象外の設定です。".into());
    }
    packet(d, 13, &[1, id, 0])?;
    Ok(File(d))
}
fn read(d: &HidDevice, id: u8) -> Result<Table> {
    let profile = request(d, 2, 0x6e, 0)?;
    let _h = file(d, id)?;
    let r = packet(d, 9, &[1])?;
    let len = u32::from_le_bytes(
        r.get(2..6)
            .ok_or("キー設定の応答長が不正です。")?
            .try_into()
            .unwrap(),
    ) as usize;
    if !(8..=1400).contains(&len) {
        return Err("対応するキー設定形式ではありません。".into());
    }
    let mut bytes = Vec::new();
    while bytes.len() < len {
        let chunk = packet(d, 8, &[1])?;
        if chunk.is_empty() {
            return Err("キー設定を読み取れません。".into());
        }
        bytes.extend(chunk);
    }
    bytes.truncate(len);
    let stride = 3;
    if bytes[0] != 48 || bytes[1] != 0 || bytes[2] == 0 || 3 + bytes[2] as usize * stride + 4 != len
    {
        return Err("未対応のキー設定形式です。".into());
    }
    Ok(Table {
        profile,
        file: id,
        bytes,
    })
}
fn write(d: &HidDevice, id: u8, bytes: &[u8]) -> Result<()> {
    let _h = file(d, id)?;
    let first = bytes.len().min(121);
    let mut header = vec![1];
    header.extend((bytes.len() as u32).to_le_bytes());
    header.extend(&bytes[..first]);
    packet(d, 6, &header)?;
    for chunk in bytes[first..].chunks(125) {
        let mut b = vec![1];
        b.extend(chunk);
        packet(d, 7, &b)?;
    }
    Ok(())
}
pub fn load(id: u8) -> Result<Table> {
    read(&open()?, id)
}
pub fn save(old: Table, index: usize, record: Vec<u8>) -> Result<Table> {
    let d = open()?;
    let current = read(&d, old.file)?;
    if current.profile != old.profile || current.bytes != old.bytes {
        return Err("キーボードの設定が変わりました。読み直してください。".into());
    }
    let entry = old.records().nth(index).ok_or("キーが見つかりません。")?;
    if entry.len() != record.len()
        || record[0] != entry[0]
        || record[1] > 1
        || record[2..]
            .iter()
            .zip(&entry[2..])
            .any(|(v, prev)| v != prev && !(1..=40).contains(v))
    {
        return Err("キー設定が範囲外です。".into());
    }
    let mut new = old.bytes.clone();
    let from = 3 + index * entry.len();
    new[from..from + entry.len()].copy_from_slice(&record);
    if new == old.bytes {
        return Ok(current);
    }
    let verify = write(&d, old.file, &new).and_then(|_| read(&d, old.file));
    if let Ok(s) = verify {
        if s.bytes == new && s.profile == old.profile {
            return Ok(s);
        }
    }
    if request(&d, 2, 0x6e, 0)? == old.profile {
        write(&d, old.file, &old.bytes)?;
        if read(&d, old.file)?.bytes == old.bytes {
            return Err("適用を確認できなかったため、元のキー設定に戻しました。".into());
        }
    }
    Err("キー設定を再読み込みして確認してください。".into())
}
pub fn key_name(id: u8) -> String {
    match id {
        4..=29 => ((b'A' + id - 4) as char).to_string(),
        30..=38 => (id - 29).to_string(),
        39 => "0".into(),
        40 => "Enter".into(),
        41 => "Esc".into(),
        42 => "Backspace".into(),
        43 => "Tab".into(),
        44 => "Space".into(),
        45..=57 => [
            "−",
            "^ / =",
            "@ / [",
            "[ / ]",
            "バックスラッシュ",
            "]",
            ";",
            ": / '",
            "半角／全角",
            ",",
            ".",
            "/",
            "Caps Lock",
        ][(id - 45) as usize]
            .into(),
        70..=78 => [
            "Print Screen",
            "Scroll Lock",
            "Pause",
            "Insert",
            "Home",
            "Page Up",
            "Delete",
            "End",
            "Page Down",
        ][(id - 70) as usize]
            .into(),
        83..=99 => format!(
            "テンキー {}",
            [
                "Num Lock", "/", "*", "−", "+", "Enter", "1", "2", "3", "4", "5", "6", "7", "8",
                "9", "0", "."
            ][(id - 83) as usize]
        ),
        101 => "メニュー".into(),
        105..=112 => [
            "左Ctrl",
            "左Shift",
            "左Alt",
            "左Windows",
            "右Ctrl",
            "右Shift",
            "右Alt",
            "右Windows",
        ][(id - 105) as usize]
            .into(),
        115..=119 => ["ろ", "かな", "￥", "変換", "無変換"][(id - 115) as usize].into(),
        122 => "Fn".into(),
        58..=69 => format!("F{}", id - 57),
        79 => "→".into(),
        80 => "←".into(),
        81 => "↓".into(),
        82 => "↑".into(),
        _ => format!("キー 0x{id:02X}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "temporarily changes one key and restores the complete original table"]
    fn key_table_roundtrip() {
        let old = load(50).unwrap();
        let index = old.records().position(|r| r[0] == 4).unwrap();
        let original = old.records().nth(index).unwrap().to_vec();
        let mut edited = original.clone();
        edited[2] = if edited[2] == 2 { 3 } else { 2 };
        let changed = save(old.clone(), index, edited.clone()).unwrap();
        let actual = changed.records().nth(index).unwrap().to_vec();
        let restored = save(changed, index, original).unwrap();
        assert_eq!(old.bytes, restored.bytes);
        assert_eq!(actual, edited);
    }
}
