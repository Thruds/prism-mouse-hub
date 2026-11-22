use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::{
            StructuredStorage::{PropVariantClear, PropVariantToStringAlloc},
            *,
        },
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Debug)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub level: f32,
    pub muted: bool,
}
pub enum Edit {
    Level(f32),
    Mute(bool),
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

unsafe fn take_string(ptr: PWSTR) -> windows::core::Result<String> {
    let result = ptr.to_string();
    CoTaskMemFree(Some(ptr.0.cast()));
    Ok(result?)
}
unsafe fn name(d: &IMMDevice) -> windows::core::Result<String> {
    let props = d.OpenPropertyStore(STGM_READ)?;
    let mut value = props.GetValue(&PKEY_Device_FriendlyName)?;
    let result = PropVariantToStringAlloc(&value);
    PropVariantClear(&mut value)?;
    take_string(result?)
}
fn belongs(name: &str) -> bool {
    name.split(['(', ')']).any(|part| {
        matches!(
            part.trim().to_ascii_lowercase().as_str(),
            "a50 x game" | "a50 x voice" | "a50 x mic" | "a50 x stream out" | "a50 x chat"
        )
    })
}
unsafe fn volume(d: &IMMDevice) -> windows::core::Result<IAudioEndpointVolume> {
    d.Activate(CLSCTX_ALL, None)
}
pub fn access(edit: Option<(String, Edit)>) -> Result<Vec<Endpoint>> {
    // Each request runs on a dedicated worker; release COM interfaces before the apartment.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _apartment = Apartment;
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        if let Some((id, op)) = edit {
            let wide: Vec<_> = id.encode_utf16().chain([0]).collect();
            let d = enumerator.GetDevice(PCWSTR(wide.as_ptr()))?;
            if !belongs(&name(&d)?) || d.GetState()? != DEVICE_STATE_ACTIVE {
                return Err("対象のA50 Xが接続されていません。".into());
            }
            let v = volume(&d)?;
            match op {
                Edit::Level(n) if (0.0..=1.0).contains(&n) => {
                    v.SetMasterVolumeLevelScalar(n, std::ptr::null())?;
                    if (v.GetMasterVolumeLevelScalar()? - n).abs() > 0.011 {
                        return Err("音量を再確認してください。".into());
                    }
                }
                Edit::Mute(m) => {
                    v.SetMute(m, std::ptr::null())?;
                    if v.GetMute()?.as_bool() != m {
                        return Err("ミュート状態を確認できませんでした。".into());
                    }
                }
                _ => return Err("音量の範囲外です。".into()),
            }
        }
        let mut endpoints = Vec::new();
        let collection = enumerator.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE)?;
        for i in 0..collection.GetCount()? {
            let d = collection.Item(i)?;
            let Ok(label) = name(&d) else { continue };
            if !belongs(&label) {
                continue;
            }
            let v = volume(&d)?;
            endpoints.push(Endpoint {
                id: take_string(d.GetId()?)?,
                name: label,
                level: v.GetMasterVolumeLevelScalar()?,
                muted: v.GetMute()?.as_bool(),
            });
        }
        if endpoints.is_empty() {
            return Err("A50 X の有効なオーディオ端子がありません。USB接続とWindowsのサウンド設定を確認してください。".into());
        }
        endpoints.sort_by_key(|e| {
            if e.name.contains("Game") {
                0
            } else if e.name.contains("Mic") {
                1
            } else {
                2
            }
        });
        Ok(endpoints)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "temporarily adjusts A50 X Game level and mute; restores both"]
    fn a50_roundtrip() {
        let endpoints = access(None).unwrap();
        for e in &endpoints {
            println!("{}: {:.1}%, mute={}", e.name, e.level * 100., e.muted);
        }
        let e = endpoints
            .iter()
            .find(|e| e.name.contains("A50 X Game"))
            .unwrap();
        let target = if e.level > 0.05 {
            e.level - 0.02
        } else {
            e.level + 0.02
        };
        let change = access(Some((e.id.clone(), Edit::Level(target))));
        let restored = access(Some((e.id.clone(), Edit::Level(e.level)))).unwrap();
        assert!(change.is_ok());
        assert!((restored.iter().find(|x| x.id == e.id).unwrap().level - e.level).abs() < 0.011);
        if !e.muted {
            let muted = access(Some((e.id.clone(), Edit::Mute(true))));
            access(Some((e.id.clone(), Edit::Mute(false)))).unwrap();
            assert!(muted.unwrap().iter().find(|x| x.id == e.id).unwrap().muted);
        }
    }
}
