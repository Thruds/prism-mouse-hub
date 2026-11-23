#[path = "mousebind.rs"]
pub mod bindings;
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
    pub wired: bool,
    pub mode: Option<u8>,
    pub battery: Option<u8>,
    pub sensor: Sensor,
    pub choices: [Vec<u16>; 2],
    pub rates: Vec<u8>,
    pub rate: u8,
}
pub enum Change {
    Sensor(Sensor, Sensor),
    Rate(u8, u8),
    Mode(u8, u8, u8),
}

pub fn presence() -> Result<(bool, bool)> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let has = |pid| {
        api.device_list().any(|d| {
            d.vendor_id() == 0x046d
                && d.product_id() == pid
                && d.usage_page() == 0xff00
                && d.usage() == 2
        })
    };
    Ok((has(0xc09b), has(0xc54d)))
}
static TRANSPORT: std::sync::Mutex<()> = std::sync::Mutex::new(());
struct Link(
    HidDevice,
    u8,
    std::cell::Cell<u8>,
    #[allow(dead_code)] std::sync::MutexGuard<'static, ()>,
);
impl Link {
    fn open() -> Result<Self> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let mut last = "PRO X 2のUSBケーブルまたはレシーバーを接続してください。".to_string();
        for (pid, index) in [(0xc09b, 0xff), (0xc54d, 1)] {
            let mut candidates = api.device_list().filter(|d| {
                d.vendor_id() == 0x046d
                    && d.product_id() == pid
                    && d.usage_page() == 0xff00
                    && d.usage() == 2
            });
            let Some(info) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() {
                return Err("同型のPRO X 2またはレシーバーを1台だけ接続してください。".into());
            }
            let guard = TRANSPORT
                .lock()
                .map_err(|_| "マウスとの通信を再開できません。")?;
            let device = match info.open_device(&api) {
                Ok(d) => d,
                Err(e) => {
                    last = e.to_string();
                    continue;
                }
            };
            let link = Self(device, index, std::cell::Cell::new(10), guard);
            match link.feature(5) {
                Ok(_) => return Ok(link),
                Err(e) => last = e,
            }
        }
        Err(last)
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
        let token = if self.2.get() >= 13 {
            11
        } else {
            self.2.get() + 1
        };
        self.2.set(token);
        msg[..4].copy_from_slice(&[17, self.1, index, fun << 4 | token]);
        msg[4..4 + payload.len()].copy_from_slice(payload);
        self.0.write(&msg).map_err(|e| e.to_string())?;
        let end = Instant::now() + Duration::from_millis(if self.1 == 0xff { 900 } else { 3000 });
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
    fn supported_rates(&self, feature: u8) -> Result<u16> {
        let connection = u8::from(self.1 != 0xff);
        let supported = word(&self.request(feature, 0, &[connection])?, 0);
        let available = word(&self.request(feature, 1, &[connection])?, 0);
        Ok(supported & available)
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
    read_link(&Link::open()?)
}
fn read_link(link: &Link) -> Result<State> {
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
    let flags = link.supported_rates(rate_id)?;
    let rates = (0..7).filter(|i| flags & (1 << i) != 0).collect::<Vec<_>>();
    let rate = link.request(rate_id, 2, &[u8::from(link.1 != 0xff)])?[0];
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
        wired: link.1 == 0xff,
        mode: link
            .feature(0x8090)
            .and_then(|i| link.request(i, 0, &[]))
            .ok()
            .map(|r| r[1]),
        name,
        battery,
        sensor: link.sensor(dpi)?,
        choices: [link.choices(dpi, 0)?, link.choices(dpi, 1)?],
        rate,
        rates,
    })
}
pub fn apply(change: Change, wired: bool) -> Result<State> {
    let link = Link::open()?;
    if wired != (link.1 == 0xff) {
        return Err("接続方式が変わりました。読み直してから適用してください。".into());
    }
    match change {
        Change::Sensor(old, new) => {
            let dpi = link.feature(0x2202)?;
            if old != link.sensor(dpi)? {
                return Err("センサー設定が変わりました。再読み込みしてください。".into());
            }
            if !link.choices(dpi, 0)?.contains(&new.x)
                || !link.choices(dpi, 1)?.contains(&new.y)
                || !(1..=3).contains(&new.lod)
            {
                return Err("対応範囲外です。".into());
            }
            let [xh, xl] = new.x.to_be_bytes();
            let [yh, yl] = new.y.to_be_bytes();
            link.exchange(dpi, 6, &[0, xh, xl, yh, yl, new.lod])?;

            std::thread::sleep(Duration::from_millis(100));
            let after = read_link(&link)?;
            if after.sensor == new {
                return Ok(after);
            }
            return Err(format!(
                "実機の値は X {} / Y {} DPI、LOD {} です。再読み込みして確認してください。",
                after.sensor.x, after.sensor.y, after.sensor.lod
            ));
        }
        Change::Mode(old, mask, value) => {
            let i = link.feature(0x8090)?;
            let current = link.request(i, 0, &[])?[1];
            if !matches!((mask, value), (1, 0 | 1) | (6, 0 | 2 | 4)) || current & mask != old & mask
            {
                return Err("モードを再読み込みしてください。".into());
            }
            link.exchange(i, 1, &[0, (current & !mask) | value, 0, mask])?;
            let after = read_link(&link)?;
            if after.mode.map(|v| v & mask) != Some(value) {
                return Err("モードの変更を確認できませんでした。".into());
            }
            return Ok(after);
        }
        Change::Rate(old, new) => {
            let rate = link.feature(0x8061)?;
            if old != link.request(rate, 2, &[u8::from(link.1 != 0xff)])?[0]
                || new > 6
                || link.supported_rates(rate)? & (1 << new) == 0
            {
                return Err("レポートレートを再読み込みしてください。".into());
            }
            let profiles = link.feature(0x8100)?;
            match link.request(profiles, 2, &[])?[0] {
                1 => bindings::set_active_rate(&link, old, new)?,
                2 => {
                    link.exchange(rate, 3, &[new])?;
                }
                _ => return Err("マウスのプロファイルモードを確認できません。".into()),
            }

            std::thread::sleep(Duration::from_millis(100));
            let after = read_link(&link)?;
            if after.rate == new {
                return Ok(after);
            }
        }
    }
    Err("レポートレートが一致しません。再読み込みしてください。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "temporarily changes the active transport rate and restores the initial setting"]
    fn rate_roundtrip() {
        let before = read().unwrap();
        let candidate = *before
            .rates
            .iter()
            .rev()
            .find(|&&r| r != before.rate && r >= 2)
            .unwrap();
        let applied = apply(Change::Rate(before.rate, candidate), before.wired);
        let actual = read().unwrap();
        if actual.rate != before.rate {
            apply(Change::Rate(actual.rate, before.rate), before.wired).unwrap();
        }
        assert_eq!(read().unwrap().rate, before.rate);
        assert_eq!(applied.unwrap().rate, candidate);
        assert_eq!(actual.rate, candidate);
    }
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
        let changed = apply(Change::Sensor(s.sensor.clone(), next.clone()), s.wired);
        let actual = read().unwrap();
        let sensor_ok = actual.sensor == next;
        apply(Change::Sensor(actual.sensor, s.sensor.clone()), s.wired).unwrap();
        assert!(changed.is_ok() && sensor_ok, "{changed:?}");
        println!("DPI {} -> {} -> {}", s.sensor.x, dpi, s.sensor.x);
        let rate = *s.rates.iter().find(|v| **v != s.rate && **v >= 2).unwrap();
        let changed = apply(Change::Rate(s.rate, rate), s.wired);
        let actual = read().unwrap();
        apply(Change::Rate(actual.rate, s.rate), s.wired).unwrap();
        assert!(changed.is_ok() && actual.rate == rate, "{changed:?}");
        println!(
            "Hz {} -> {} -> {}",
            125u32 << s.rate,
            125u32 << rate,
            125u32 << s.rate
        );
    }
}
