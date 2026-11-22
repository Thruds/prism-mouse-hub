use super::{open, report, Result};
use hidapi::HidDevice;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Playback,
    Mic,
}
impl Target {
    fn selector(self) -> u8 {
        u8::from(self == Self::Playback)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Equalizer {
    pub target: Target,
    // Keep the original preamp and all unedited band bytes from this device.
    frame: [u8; 51],
}

impl Equalizer {
    fn parse(target: Target, raw: Vec<u8>) -> Result<Self> {
        let frame: [u8; 51] = raw.try_into().map_err(|_| "EQの応答長が一致しません。")?;
        for band in frame[1..].chunks_exact(5) {
            if !(20..=20000).contains(&u16::from_be_bytes([band[0], band[1]]))
                || u16::from_be_bytes([band[3], band[4]]) > 240
            {
                return Err("このEQの値は編集範囲外です。".into());
            }
        }
        Ok(Self { target, frame })
    }
    pub fn band(&self, index: usize) -> (u16, f32) {
        let i = 1 + 5 * index;
        (
            u16::from_be_bytes([self.frame[i], self.frame[i + 1]]),
            (f32::from(self.frame[i + 4]) - 120.) / 20.,
        )
    }
    pub fn bandwidth(&self, index: usize) -> f32 {
        f32::from(self.frame[3 + 5 * index]) / 32.
    }
    pub fn set_bandwidth(&mut self, index: usize, q: f32) {
        self.frame[3 + 5 * index] = (q * 32.).round().clamp(1., 255.) as u8;
    }
    pub fn set_band(&mut self, index: usize, hz: u16, db: f32) {
        let i = 1 + 5 * index;
        self.frame[i..i + 2].copy_from_slice(&hz.clamp(20, 20000).to_be_bytes());
        self.frame[i + 4] = (db.clamp(-6., 6.) * 20. + 120.).round() as u8;
    }
}

fn read(d: &HidDevice, target: Target) -> Result<Equalizer> {
    Equalizer::parse(target, report(d, 13, 0x1e, &[target.selector(), 3])?)
}
pub fn access(target: Target, edit: Option<(Equalizer, Equalizer)>) -> Result<Equalizer> {
    let d = open()?;
    let current = read(&d, target)?;
    let Some((old, new)) = edit else {
        return Ok(current);
    };
    if current != old || new.target != target {
        return Err("本体のEQが変わりました。読み直してから適用してください。".into());
    }
    let mut payload = vec![target.selector(), 3];
    payload.extend_from_slice(&new.frame);
    let ack = report(&d, 13, 0x2d, &payload);
    let actual = read(&d, target)?;
    if actual != new {
        ack?;
        return Err("本体のEQが指定した値と一致しません。再読み込みしてください。".into());
    }
    Ok(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_one_band_preserves_other_bands_and_preamp() {
        let mut bytes = vec![0xfd];
        for hz in [20u16, 48, 92, 475, 184, 1285, 4076, 9273, 14900, 19494] {
            bytes.extend(hz.to_be_bytes());
            bytes.extend([22, 0, 120]);
        }
        let mut eq = Equalizer::parse(Target::Playback, bytes.clone()).unwrap();
        eq.set_band(3, 480, -2.25);
        eq.set_bandwidth(3, 1.);
        assert_eq!(eq.band(3), (480, -2.25));
        assert_eq!(eq.bandwidth(3), 1.);
        assert_eq!(eq.frame[..16], bytes[..16]);
        assert_eq!(eq.frame[21..], bytes[21..]);
        bytes[4] = 1;
        assert!(Equalizer::parse(Target::Mic, bytes).is_err());
    }
    #[test]
    #[ignore = "edits and restores one band on both real A50 X equalizers"]
    fn eq_roundtrip() {
        for target in [Target::Playback, Target::Mic] {
            let old = access(target, None).unwrap();
            let mut next = old.clone();
            let (hz, db) = old.band(0);
            next.set_bandwidth(0, old.bandwidth(0) + 1. / 32.);
            next.set_band(
                0,
                if hz == 20000 { hz - 1 } else { hz + 1 },
                if db > -6. { db - 0.05 } else { db + 0.05 },
            );
            let changed = access(target, Some((old.clone(), next.clone())));
            let actual = access(target, None).unwrap();
            let restored = access(target, Some((actual.clone(), old.clone()))).unwrap();
            assert_eq!(restored, old);
            assert_eq!(actual, next);
            assert!(changed.is_ok());
        }
    }
}
