use super::{Action, Result, KEYS};
use crate::keyboard::{keys::packet, open, request};
use hidapi::HidDevice;

const HANDLE: u8 = 4;

struct File<'a>(&'a HidDevice);
impl Drop for File<'_> {
    fn drop(&mut self) {
        let _ = packet(self.0, 5, &[1, HANDLE]);
    }
}
fn file(d: &HidDevice, id: u16) -> Result<File<'_>> {
    let [lo, hi] = id.to_le_bytes();
    packet(d, 13, &[HANDLE, lo, hi])?;
    Ok(File(d))
}
fn read(d: &HidDevice, id: u16) -> Result<Vec<u8>> {
    let _file = file(d, id)?;
    let size = packet(d, 9, &[HANDLE])?;
    let n = u32::from_le_bytes(
        size.get(2..6)
            .ok_or("サイズ応答が不正です。")?
            .try_into()
            .unwrap(),
    ) as usize;
    if n > 32768 {
        return Err("設定ファイルが大きすぎます。".into());
    }
    let mut bytes = Vec::new();
    while bytes.len() < n {
        let chunk = packet(d, 8, &[HANDLE])?;
        if chunk.is_empty() {
            return Err("本体からデータを読み出せません。".into());
        }
        bytes.extend(chunk);
    }
    bytes.truncate(n);
    Ok(bytes)
}
fn write(d: &HidDevice, id: u16, bytes: &[u8]) -> Result<()> {
    let _file = file(d, id)?;
    let first = bytes.len().min(121);
    let mut buf = vec![HANDLE];
    buf.extend((bytes.len() as u32).to_le_bytes());
    buf.extend(&bytes[..first]);
    packet(d, 6, &buf)?;
    for chunk in bytes[first..].chunks(125) {
        let mut buf = vec![HANDLE];
        buf.extend(chunk);
        packet(d, 7, &buf)?;
    }
    Ok(())
}
fn word(b: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(
        b.get(at..at + 2)
            .ok_or("プロファイル形式を確認できません。")?
            .try_into()
            .unwrap(),
    ))
}
fn resource(b: &[u8], at: usize) -> Result<u16> {
    let id = word(b, at)?;
    if !(0x6d60..=0x7fff).contains(&id) {
        return Err("未対応の保存先です。".into());
    }
    Ok(id)
}
// Lamp indices match standard keyboard usages through Application (0x65).
// The remaining indices belong to the vendor's lighting namespace.
fn usage(scan: u16) -> Result<u8> {
    let key = KEYS
        .iter()
        .find(|k| k.scan == scan)
        .ok_or("キーが見つかりません。")?;
    match scan {
        0x1d => Ok(0xe0),
        0x2a => Ok(0xe1),
        0x38 => Ok(0xe2),
        0x15b => Ok(0xe3),
        0x11d => Ok(0xe4),
        0x36 => Ok(0xe5),
        0x73 => Ok(0x87),
        0x70 => Ok(0x88),
        0x7d => Ok(0x89),
        0x79 => Ok(0x8a),
        0x7b => Ok(0x8b),
        _ if (4..=101).contains(&key.led) => Ok(key.led),
        _ => Err(format!("{} は本体マクロに指定できません。", key.label)),
    }
}
fn encode(actions: &[Action]) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut push = |event: &[u8]| {
        let pos = body.len() % 8;
        if pos + event.len() > 8 {
            body.resize(body.len() + 8 - pos, 0);
        }
        body.extend_from_slice(event);
    };
    for action in actions {
        match action {
            Action::Chord(keys) => {
                for k in keys {
                    push(&[1, usage(*k)?]);
                }
                push(&[12, 24]);
                for k in keys.iter().rev() {
                    push(&[2, usage(*k)?]);
                }
            }
            Action::Wait(0) => (),
            Action::Wait(ms) if *ms <= 255 => push(&[12, *ms as u8]),
            Action::Wait(ms) => {
                let [lo, hi] = (*ms as u16).to_le_bytes();
                push(&[7, lo, hi]);
            }
        }
    }
    body.resize(body.len().div_ceil(8) * 8, 0);
    let mut out = vec![0xac, 0x30];
    out.extend(((body.len() / 8) as u16).to_le_bytes());
    out.resize(16, 0);
    out.extend(body);
    Ok(out)
}
#[derive(PartialEq)]
struct Target {
    slot: u16,
    id: u16,
    original: Vec<u8>,
}
fn target(d: &HidDevice, scan: u16) -> Result<Target> {
    let trigger = KEYS
        .iter()
        .find(|k| k.scan == scan)
        .ok_or("キーが見つかりません。")?
        .led;
    if request(d, 2, 3, 0)? != 1 {
        return Err("キー別RGB画面で「本体の照明に戻す」を押してから保存してください。".into());
    }
    let slot = request(d, 2, 110, 0)?;
    let directory = read(d, 15)?;
    let count = word(&directory, 2)? as usize;
    if word(&directory, 0)? != 19
        || count > 50
        || directory.len() != 4 + 2 * count
        || slot as usize >= count
    {
        return Err("使用中のプロファイルを確認できません。".into());
    }
    let mut selected = None;
    let mut ids = Vec::new();
    for i in 0..count {
        let profile = read(d, resource(&directory, 4 + 2 * i)?)?;
        if word(&profile, 0)? != 0xf11e {
            return Err("未対応のプロファイルです。".into());
        }
        let map = read(d, resource(&profile, 6)?)?;
        if !map.starts_with(&[45, 0, 0, 0]) || (map.len() - 4) % 8 != 0 {
            return Err("未対応のキー割り当て形式です。".into());
        }
        for entry in map[4..].chunks_exact(8) {
            let id = resource(entry, 4)?;
            ids.push(id);
            if i == slot as usize && entry[..4] == [trigger, 1, 0, 0] && word(entry, 6)? == 1 {
                selected = Some(id);
            }
        }
    }
    let id = selected
        .ok_or("先にこのキーを本体で一度記録してください。手順は保存ボタンの下にあります。")?;
    if ids.iter().filter(|&&other| other == id).count() != 1 {
        return Err("複数の割り当てで共有されているため編集できません。".into());
    }
    let original = read(d, id)?;
    if word(&original, 0)? != 0x30ac
        || original.len() != 16 + 8 * word(&original, 2)? as usize
        || original[4..16] != [0; 12]
    {
        return Err("未対応のマクロ形式です。".into());
    }
    Ok(Target { slot, id, original })
}
pub(super) fn save(scan: u16, actions: &[Action]) -> Result<String> {
    let bytes = encode(actions)?;
    let d = open()?;
    let current = target(&d, scan)?;
    if current != target(&d, scan)? {
        return Err("プロファイルが変更されました。もう一度お試しください。".into());
    }
    if current.original != bytes {
        let edit = write(&d, current.id, &bytes);
        if read(&d, current.id).ok().as_ref() != Some(&bytes) {
            write(&d, current.id, &current.original)?;
            if read(&d, current.id)? != current.original {
                return Err("元のマクロを復元できませんでした。".into());
            }
            return Err(edit
                .err()
                .unwrap_or_else(|| "保存内容が一致しなかったため元に戻しました。".into()));
        }
    }
    Ok(format!(
        "本体のプロファイル {} に保存し、読み戻して確認しました。",
        current.slot + 1
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_boundaries() {
        let b = encode(&super::super::parse("A, 300ms, B").unwrap()).unwrap();
        assert_eq!(
            &b[16..],
            &[1, 4, 12, 24, 2, 4, 0, 0, 7, 44, 1, 1, 5, 12, 24, 0, 2, 5, 0, 0, 0, 0, 0, 0]
        );
    }
    #[test]
    #[ignore = "writes A then B to an existing F12 recording on the active hardware profile"]
    fn authorized_f12_save() {
        println!(
            "{}",
            save(0x58, &super::super::parse("A, 80ms, B").unwrap()).unwrap()
        );
    }
}
