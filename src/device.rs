use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};

pub type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, PartialEq)]
pub struct Sensor {
    pub x: u16,
    pub y: u16,
    pub lod: u8,
}
#[derive(Debug)]
pub struct State {
    pub name: String,
    pub battery: Option<u8>,
    pub sensor: Sensor,
    pub choices: [Vec<u16>; 2],
    pub rates: Vec<u8>,
    pub rate: u8,
}
pub enum Change {
    Sensor(Sensor, Sensor),
    Rate(u8, u8),
}

struct Link(HidDevice);
impl Link {
    fn open() -> Result<Self> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let mut matches = api.device_list().filter(|d| {
            d.vendor_id() == 0x046d
                && d.product_id() == 0xc54d
                && d.usage_page() == 0xff00
                && d.usage() == 2
        });
        let info = matches
            .next()
            .ok_or("レシーバーを接続して再読み込みしてください。")?;
        if matches.next().is_some() {
            return Err("同型レシーバーを1台だけ接続してください。".into());
        }
        Ok(Self(info.open_device(&api).map_err(|e| e.to_string())?))
    }
    fn request(&self, index: u8, fun: u8, payload: &[u8]) -> Result<[u8; 16]> {
        let result = self.exchange(index, fun, payload);
        // Sleeping receivers occasionally miss the first read. Never repeat a write.
        if matches!(&result,Err(msg) if msg.starts_with("応答がありません")) {
            return self.exchange(index, fun, payload);
        }
        result
    }
    fn exchange(&self, index: u8, fun: u8, payload: &[u8]) -> Result<[u8; 16]> {
        let mut msg = [0; 20];
        msg[..4].copy_from_slice(&[17, 1, index, fun << 4 | 13]);
        msg[4..4 + payload.len()].copy_from_slice(payload);
        self.0.write(&msg).map_err(|e| e.to_string())?;
        let end = Instant::now() + Duration::from_millis(650);
        while Instant::now() < end {
            let mut r = [0; 20];
            let n = self
                .0
                .read_timeout(&mut r, 100)
                .map_err(|e| e.to_string())?;
            if n != 20 || r[..2] != msg[..2] {
                continue;
            }
            if r[2..4] == msg[2..4] {
                return Ok(r[4..].try_into().unwrap());
            }
            if r[2] == 0xff && r[3..5] == msg[2..4] {
                return Err(format!("マウスが操作を拒否しました（{:02X}）。", r[5]));
            }
        }
        Err("応答がありません。マウスを動かして再読み込みしてください。".into())
    }
    fn feature(&self, id: u16) -> Result<u8> {
        let i = self.request(0, 0, &id.to_be_bytes())?[0];
        if i == 0 {
            Err(format!("このマウスは機能 {id:04X} に対応していません。"))
        } else {
            Ok(i)
        }
    }
    fn sensor(&self, i: u8) -> Result<Sensor> {
        let r = self.request(i, 5, &[0])?;
        let axis = |p| {
            let v = word(&r, p);
            if v == 0 {
                word(&r, p + 2)
            } else {
                v
            }
        };
        Ok(Sensor {
            x: axis(1),
            y: axis(5),
            lod: r[9],
        })
    }
    fn choices(&self, i: u8, axis: u8) -> Result<Vec<u16>> {
        let mut buf = Vec::new();
        for page in 0..32 {
            let r = self.request(i, 2, &[0, axis, page])?;
            buf.extend_from_slice(&r[3..]);
            if r.ends_with(&[0, 0]) {
                return decode(&buf);
            }
        }
        Err("DPI範囲を取得できませんでした。".into())
    }
}
fn word(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}
fn decode(buf: &[u8]) -> Result<Vec<u16>> {
    let mut result = Vec::new();
    let mut words = buf.chunks_exact(2).map(|c| word(c, 0));
    while let Some(v) = words.next() {
        if v == 0 {
            break;
        }
        if v >= 0xe000 {
            let step = (v & 0x1fff) as usize;
            let start = *result.last().ok_or("DPIの始点を取得できませんでした。")? as u32;
            let end = words.next().ok_or("DPIの終点を取得できませんでした。")? as u32;
            if step == 0 || end <= start {
                return Err("DPI範囲が不正です。".into());
            }
            result.extend((start + step as u32..=end).step_by(step).map(|v| v as u16));
        } else {
            result.push(v);
        }
    }
    if result.is_empty() {
        return Err("DPI候補がありません。".into());
    }
    Ok(result)
}
pub fn read() -> Result<State> {
    let link = Link::open()?;
    let name_id = link.feature(5).or_else(|_| link.feature(5))?;
    let len = link.request(name_id, 0, &[])?[0] as usize;
    let mut bytes = Vec::new();
    while bytes.len() < len {
        bytes.extend(link.request(name_id, 1, &[bytes.len() as u8])?);
    }
    let name = String::from_utf8_lossy(&bytes[..len]).to_string();
    let dpi = link.feature(0x2202)?;
    if link.request(dpi, 1, &[0])?[2] & 3 != 3 {
        return Err("このセンサー構成には対応していません。".into());
    }
    let rate_id = link.feature(0x8061)?;
    let flags = word(&link.request(rate_id, 1, &[])?, 0);
    let rates = (0..7).filter(|i| flags & (1 << i) != 0).collect::<Vec<_>>();
    let rate = link.request(rate_id, 2, &[1])?[0];
    if !rates.contains(&rate) {
        return Err("レポートレートを確認できませんでした。".into());
    }
    let battery = link
        .feature(0x1004)
        .and_then(|i| link.request(i, 1, &[]))
        .ok()
        .map(|r| r[0])
        .filter(|n| *n <= 100);
    Ok(State {
        name,
        battery,
        sensor: link.sensor(dpi)?,
        choices: [link.choices(dpi, 0)?, link.choices(dpi, 1)?],
        rate,
        rates,
    })
}
pub fn apply(change: Change) -> Result<State> {
    let link = Link::open()?;
    match change {
        Change::Sensor(old, new) => {
            let dpi = link.feature(0x2202)?;
            if old != link.sensor(dpi)? {
                return Err("センサー設定が変わりました。再読み込みしてください。".into());
            }
            if !link.choices(dpi, 0)?.contains(&new.x)
                || !link.choices(dpi, 1)?.contains(&new.y)
                || new.lod > 2
            {
                return Err("対応範囲外です。".into());
            }
            let [xh, xl] = new.x.to_be_bytes();
            let [yh, yl] = new.y.to_be_bytes();
            link.exchange(dpi, 6, &[0, xh, xl, yh, yl, new.lod])?;
            drop(link);
            std::thread::sleep(Duration::from_millis(100));
            let after = read()?;
            if after.sensor == new {
                return Ok(after);
            }
            return Err(format!(
                "実機の値は X {} / Y {} DPI、LOD {} です。再読み込みして確認してください。",
                after.sensor.x, after.sensor.y, after.sensor.lod
            ));
        }
        Change::Rate(old, new) => {
            let rate = link.feature(0x8061)?;
            if old != link.request(rate, 2, &[1])?[0]
                || new > 6
                || link.request(rate, 1, &[])?[1] & (1 << new) == 0
            {
                return Err("レポートレートを再読み込みしてください。".into());
            }
            link.exchange(rate, 3, &[new])?;
            drop(link);
            std::thread::sleep(Duration::from_millis(100));
            let after = read()?;
            if after.rate == new {
                return Ok(after);
            }
        }
    }
    Err("無線のレポートレートが一致しません。再読み込みしてください。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_across_page_boundary() {
        assert_eq!(
            decode(&[0, 100, 0xe0, 50, 0, 200, 0, 0]).unwrap(),
            vec![100, 150, 200]
        );
        assert!(decode(&[0, 100, 0xe0, 0, 0, 200]).is_err());
    }
    #[test]
    #[ignore = "temporarily changes real hardware settings and restores the original values"]
    fn hardware_roundtrip() {
        let s = read().unwrap();
        println!(
            "{}: {:?}, {} Hz, battery {:?}, {} DPI choices",
            s.name,
            s.sensor,
            125u32 << s.rate,
            s.battery,
            s.choices[0].len()
        );
        let mut next = s.sensor.clone();
        let dpi = [800, 1600, 400]
            .into_iter()
            .find(|v| *v != next.x && s.choices.iter().all(|a| a.contains(v)))
            .unwrap();
        next.x = dpi;
        next.y = dpi;
        let changed = apply(Change::Sensor(s.sensor.clone(), next.clone()));
        let actual = read().unwrap();
        let sensor_ok = actual.sensor == next;
        apply(Change::Sensor(actual.sensor, s.sensor.clone())).unwrap();
        assert!(changed.is_ok() && sensor_ok, "{changed:?}");
        println!("DPI {} -> {} -> {}", s.sensor.x, dpi, s.sensor.x);
        let rate = *s.rates.iter().find(|v| **v != s.rate && **v >= 2).unwrap();
        let changed = apply(Change::Rate(s.rate, rate));
        let actual = read().unwrap();
        apply(Change::Rate(actual.rate, s.rate)).unwrap();
        assert!(changed.is_ok() && actual.rate == rate, "{changed:?}");
        println!(
            "wireless Hz {} -> {} -> {}",
            125u32 << s.rate,
            125u32 << rate,
            125u32 << s.rate
        );
    }
}
