use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Copy, Debug)]
pub enum Field {
    Volume,
    Sidetone,
    Brightness,
}
impl Field {
    pub fn spec(self) -> (u8, u8, usize, u8) {
        match self {
            Self::Volume => (8, 0x1b, 2, 21),
            Self::Sidetone => (9, 0x1c, 3, 6),
            Self::Brightness => (15, 0x1c, 0, 100),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Status {
    pub levels: [u8; 3],
    pub battery: u8,
    pub mix: u8,
}
fn report(d: &HidDevice, cmd: u8, token: u8, payload: &[u8]) -> Result<Vec<u8>> {
    let mut buf = [0; 64];
    buf[..6].copy_from_slice(&[2, 12, 3 + payload.len() as u8, 0, cmd, token]);
    buf[6..6 + payload.len()].copy_from_slice(payload);
    d.write(&buf).map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_millis(800);
    while Instant::now() < end {
        let n = d.read_timeout(&mut buf, 100).map_err(|e| e.to_string())?;
        if n >= 6 && buf[..2] == [2, 12] && buf[4..6] == [cmd, token] && buf[2] >= 3 {
            let len = 3 + buf[2] as usize;
            if len <= n {
                return Ok(buf[6..len].to_vec());
            }
        }
    }
    Err("A50 X 本体が応答しません。ベースステーションの入力とUSB接続を確認してください。".into())
}
fn level(d: &HidDevice, f: Field) -> Result<u8> {
    let (cmd, _, offset, max) = f.spec();
    report(d, cmd, 0x0c, &[])?
        .get(offset)
        .copied()
        .filter(|v| *v <= max)
        .ok_or("本体の応答形式を確認できません。".into())
}
#[path = "eq.rs"]
pub mod eq;
fn open() -> Result<HidDevice> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let mut candidates = api.device_list().filter(|d| {
        d.vendor_id() == 0x046d
            && d.product_id() == 0x0b0b
            && d.usage_page() == 0xff32
            && d.usage() == 0x74
    });
    let info = candidates
        .next()
        .ok_or("ベースステーションが見つかりません。")?;
    if candidates.next().is_some() {
        return Err("A50 X を1台だけ接続してください。".into());
    }
    info.open_device(&api).map_err(|e| e.to_string())
}
pub fn access(edit: Option<(Field, u8, u8)>) -> Result<Status> {
    let d = open()?;
    if let Some((f, old, new)) = edit {
        let (cmd, token, _, max) = f.spec();
        if new > max || level(&d, f)? != old {
            return Err("本体の値が変わりました。再読み込みしてください。".into());
        }
        let payload = match f {
            Field::Volume => vec![255, new],
            Field::Sidetone => vec![1, 255, new],
            Field::Brightness => vec![new],
        };
        let ack = report(&d, cmd, token, &payload);
        if level(&d, f)? != new {
            ack?;
            return Err("変更後の値が一致しません。".into());
        }
    }
    let single = |cmd| {
        report(&d, cmd, 0x0c, &[])?
            .first()
            .copied()
            .ok_or_else(|| "応答に値がありません。".to_string())
    };
    Ok(Status {
        levels: [
            level(&d, Field::Volume)?,
            level(&d, Field::Sidetone)?,
            level(&d, Field::Brightness)?,
        ],
        battery: single(6)?,
        mix: single(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "temporarily changes headset levels and restores them"]
    fn headset_roundtrip() {
        for (i, f) in [Field::Volume, Field::Sidetone, Field::Brightness]
            .into_iter()
            .enumerate()
        {
            let old = access(None).unwrap().levels[i];
            let next = if old == 0 { 1 } else { old - 1 };
            let changed = access(Some((f, old, next)));
            let actual = access(None).unwrap().levels[i];
            let restored = access(Some((f, actual, old))).unwrap();
            assert!(changed.is_ok());
            assert_eq!(actual, next);
            assert_eq!(restored.levels[i], old);
        }
    }
}
