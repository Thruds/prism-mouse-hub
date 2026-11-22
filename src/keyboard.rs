#[path = "keytable.rs"]
pub mod keys;
use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub brightness: u16,
    pub rate: u16,
    pub max_rate: u16,
    pub flags: [Option<u16>; 3],
}
#[derive(Clone, Copy)]
pub enum Edit {
    Brightness(u16, u16),
    Rate(u16, u16),
    Flag(usize, u16, u16),
}
pub(crate) fn request(d: &HidDevice, command: u8, property: u8, value: u16) -> Result<u16> {
    let mut out = [0; 65];
    let [lo, hi] = value.to_le_bytes();
    out[1..7].copy_from_slice(&[8, command, property, 0, lo, hi]);
    d.write(&out).map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_millis(700);
    while Instant::now() < end {
        let mut reply = [0; 1024];
        let n = d.read_timeout(&mut reply, 100).map_err(|e| e.to_string())?;
        if n < 5 || reply[1] != command || !matches!(reply[0], 0 | 8) {
            continue;
        }
        if reply[2] != 0 {
            return Err(format!(
                "K70 MAX が設定を受け付けませんでした（{}）。",
                reply[2]
            ));
        }
        return Ok(u16::from_le_bytes([reply[3], reply[4]]));
    }
    Err("K70 MAX が応答しません。USB接続を確認してください。".into())
}
pub(crate) fn open() -> Result<HidDevice> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let mut matches = api.device_list().filter(|d| {
        d.vendor_id() == 0x1b1c
            && d.product_id() == 0x1bc0
            && d.usage_page() == 0xff42
            && d.usage() == 1
    });
    let info = matches
        .next()
        .ok_or("K70 MAX が見つかりません。USB接続を確認してください。")?;
    if matches.next().is_some() {
        return Err("K70 MAX を1台だけ接続してください。".into());
    }
    info.open_device(&api).map_err(|e| e.to_string())
}
fn read(d: &HidDevice) -> Result<Settings> {
    let get = |p| request(&d, 2, p, 0);
    if get(0x12)? != 0x1bc0 {
        return Err("K70 MAX の識別情報が一致しません。".into());
    }
    let max_rate = get(0x96)?.min(7);
    let brightness = get(2)?;
    let rate = get(1)?;
    if brightness > 1000 || !(1..=max_rate).contains(&rate) {
        return Err("対応範囲外の設定値が返りました。再読み込みしてください。".into());
    }
    Ok(Settings {
        brightness,
        rate,
        max_rate,
        flags: [get(0xd6).ok(), get(0x45).ok(), get(0x4a).ok()],
    })
}
pub fn access(edit: Option<Edit>) -> Result<Settings> {
    let d = open()?;
    let state = read(&d)?;
    let Some(op) = edit else { return Ok(state) };
    let (prop, expected, new, actual) = match op {
        Edit::Brightness(old, n) if n <= 1000 => (2, old, n, state.brightness),
        Edit::Rate(old, n) if (1..=state.max_rate).contains(&n) => (1, old, n, state.rate),
        Edit::Flag(i, old, new) if i < 3 && (if i == 2 { new < 16 } else { new < 2 }) => (
            [0xd6, 0x45, 0x4a][i],
            old,
            new,
            state.flags[i].ok_or("非対応の設定です。")?,
        ),
        _ => return Err("対応範囲外です。".into()),
    };
    if actual != expected {
        return Err("キーボードの設定が変わりました。再読み込みしてください。".into());
    }
    let ack = request(&d, 1, prop, new);
    if prop != 1 {
        ack?;
        let result = read(&d)?;
        if match op {
            Edit::Flag(i, _, _) => result.flags[i] == Some(new),
            _ => result.brightness == new,
        } {
            return Ok(result);
        }
    } else {
        // Changing the USB report interval restarts the interface, sometimes before its ACK.
        drop(d);
        let end = Instant::now() + Duration::from_secs(8);
        std::thread::sleep(Duration::from_millis(650));
        while Instant::now() < end {
            if let Ok(result) = open().and_then(|d| read(&d)) {
                if result.rate == new {
                    return Ok(result);
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        ack?;
    }
    Err("書き込み後の設定を確認できませんでした。再読み込みしてください。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "temporarily adjusts K70 MAX brightness and polling rate; restores both"]
    fn k70_roundtrip() {
        let s = access(None).unwrap();
        println!("initial {:?}", s);
        for (prop, old, next) in [
            (2, s.brightness, if s.brightness == 900 { 950 } else { 900 }),
            (
                1,
                s.rate,
                if s.rate == s.max_rate {
                    s.rate.saturating_sub(1).max(1)
                } else {
                    s.max_rate
                },
            ),
        ] {
            let op = |from, to| {
                if prop == 2 {
                    Edit::Brightness(from, to)
                } else {
                    Edit::Rate(from, to)
                }
            };
            let result = access(Some(op(old, next)));
            let current = access(None).unwrap();
            let actual = if prop == 2 {
                current.brightness
            } else {
                current.rate
            };
            let restored = access(Some(op(actual, old))).unwrap();
            println!("property {prop}: {old} -> {actual} -> {:?}", restored);
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(actual, next);
        }
    }
}
