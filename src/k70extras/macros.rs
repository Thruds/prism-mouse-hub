#[path = "onboard.rs"]
mod onboard;
use super::rgb::KEYS;
use crate::{glass, hint, pill};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    mem::size_of,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        UI::{
            Input::{KeyboardAndMouse::*, *},
            WindowsAndMessaging::*,
        },
    },
};

type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
struct Profile {
    enabled: bool,
    bindings: Vec<Binding>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Binding {
    trigger: u16,
    sequence: String,
}
#[derive(Clone, Debug, PartialEq)]
enum Action {
    Chord(Vec<u16>),
    Wait(u64),
}
fn scan(token: &str) -> Option<u16> {
    let token = match token.to_ascii_lowercase().as_str() {
        "comma" => ",",
        "numplus" => "Num +",
        "ctrl" => "左Ctrl",
        "shift" => "左Shift",
        "alt" => "Alt",
        "win" => "Win",
        "space" => "Space",
        _ => token,
    };
    KEYS.iter()
        .find(|k| k.scan != 0 && k.label.eq_ignore_ascii_case(token))
        .map(|k| k.scan)
}
fn parse(s: &str) -> Result<Vec<Action>> {
    let mut result = Vec::new();
    for step in s.split(',').map(str::trim) {
        if result.len() >= 64 {
            return Err("1件のマクロには64操作まで登録できます。".into());
        }
        if let Some(ms) = step.strip_suffix("ms") {
            let ms = ms
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|v| *v <= 5000)
                .ok_or("待ち時間は0〜5000msで入力してください。")?;
            result.push(Action::Wait(ms));
        } else {
            let mut chord = Vec::new();
            for key in step.split('+').map(str::trim) {
                let key =
                    scan(key).ok_or_else(|| format!("キー名「{key}」を確認してください。"))?;
                if chord.len() >= 6 || chord.contains(&key) {
                    return Err("同時押しには異なるキーを6個まで指定できます。".into());
                }
                chord.push(key);
            }
            result.push(Action::Chord(chord));
        }
    }
    if !result.iter().any(|a| matches!(a, Action::Chord(_))) {
        return Err("入力するキーを1つ以上指定してください。".into());
    }
    Ok(result)
}
fn path() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("保存場所を確認できません。")?)
            .join("Prism Hub")
            .join("k70-macros.json"),
    )
}
fn load() -> Result<Profile> {
    match std::fs::read(path()?) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Profile::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn save(p: &Profile) -> Result<()> {
    let path = path()?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, serde_json::to_vec(p).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    std::fs::rename(tmp, path).map_err(|e| e.to_string())
}
fn make_input(scan: u16, up: bool) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if scan & 0x100 != 0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: scan & 255,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
fn play(actions: &[Action], active: &Arc<Mutex<Profile>>) -> Result<()> {
    for action in actions {
        if !active.lock().map_err(|e| e.to_string())?.enabled {
            break;
        }
        match action {
            Action::Wait(ms) => thread::sleep(Duration::from_millis(*ms)),
            Action::Chord(keys) => {
                let inputs: Vec<_> = keys
                    .iter()
                    .map(|&k| make_input(k, false))
                    .chain(keys.iter().rev().map(|&k| make_input(k, true)))
                    .collect();
                let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) } as usize;
                if sent != inputs.len() {
                    if sent > 0 {
                        let release: Vec<_> = keys
                            .iter()
                            .take(sent.min(keys.len()))
                            .rev()
                            .map(|&k| make_input(k, true))
                            .collect();
                        unsafe {
                            SendInput(&release, size_of::<INPUT>() as i32);
                        }
                    }
                    return Err(
                        "Windowsが入力を受け付けませんでした。対象アプリの権限を確認してください。"
                            .into(),
                    );
                }
            }
        }
    }
    Ok(())
}
fn matches_path(path: &str) -> bool {
    path.split('#').nth(1).is_some_and(|s| {
        let mut parts = s.split('&');
        parts.any(|p| p.eq_ignore_ascii_case("VID_1B1C"))
            && s.split('&').any(|p| p.eq_ignore_ascii_case("PID_1BC0"))
    })
}
unsafe fn is_k70(h: HANDLE) -> bool {
    if h.is_invalid() {
        return false;
    }
    let mut len = 0;
    if GetRawInputDeviceInfoW(Some(h), RIDI_DEVICENAME, None, &mut len) == u32::MAX
        || !(1..=4096).contains(&len)
    {
        return false;
    }
    let mut name = vec![0u16; len as usize];
    if GetRawInputDeviceInfoW(
        Some(h),
        RIDI_DEVICENAME,
        Some(name.as_mut_ptr().cast()),
        &mut len,
    ) == u32::MAX
    {
        return false;
    }
    matches_path(&String::from_utf16_lossy(&name))
}
fn listener(
    shared: Arc<Mutex<Profile>>,
    ready: mpsc::Sender<Result<isize>>,
    status: Arc<Mutex<String>>,
) {
    // Each desktop session should dispatch a physical press only once.
    use std::os::windows::fs::OpenOptionsExt;
    let claim = (|| -> Result<std::fs::File> {
        let lock = path()?.with_file_name("k70-listener.lock");
        std::fs::create_dir_all(lock.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::OpenOptions::new().create(true).write(true).share_mode(0).open(lock)
            .map_err(|e|format!("マクロの入力待ちを開始できません。ほかのPrism Hubが起動していないか確認してください。{e}"))
    })();
    let _claim = match claim {
        Ok(f) => f,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    unsafe {
        let init = (|| -> windows::core::Result<HWND> {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Prism Hub K70"),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )?;
            let result = RegisterRawInputDevices(
                &[RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: 6,
                    dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                    hwndTarget: hwnd,
                }],
                size_of::<RAWINPUTDEVICE>() as u32,
            );
            if result.is_err() {
                let _ = DestroyWindow(hwnd);
            }
            result.map(|_| hwnd)
        })();
        let hwnd = match init {
            Ok(h) => h,
            Err(e) => {
                let _ = ready.send(Err(e.to_string()));
                return;
            }
        };
        let _ = ready.send(Ok(hwnd.0 as isize));
        let mut msg = MSG::default();
        let mut pressed = HashSet::new();
        let mut devices = std::collections::HashMap::new();
        let (tx, rx) = mpsc::sync_channel::<Vec<Action>>(0);
        let config = shared.clone();
        thread::spawn(move || {
            while let Ok(a) = rx.recv() {
                if let Err(e) = play(&a, &config) {
                    if let Ok(mut msg) = status.lock() {
                        *msg = e;
                    }
                }
            }
        });
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WM_APP + 1 {
                break;
            }
            if msg.message == WM_INPUT_DEVICE_CHANGE {
                devices.remove(&msg.lParam.0);
                pressed.retain(|(h, _)| *h != msg.lParam.0);
            }
            if msg.message == WM_INPUT {
                let mut raw = RAWINPUT::default();
                let mut n = size_of::<RAWINPUT>() as u32;
                let got = GetRawInputData(
                    HRAWINPUT(msg.lParam.0 as _),
                    RID_INPUT,
                    Some((&mut raw as *mut RAWINPUT).cast()),
                    &mut n,
                    size_of::<RAWINPUTHEADER>() as u32,
                );
                if got != u32::MAX
                    && got as usize >= size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>()
                    && raw.header.dwType == 1
                {
                    let h = raw.header.hDevice;
                    if *devices.entry(h.0 as isize).or_insert_with(|| is_k70(h)) {
                        let key = raw.data.keyboard;
                        let sc = key.MakeCode | if key.Flags & 2 != 0 { 0x100 } else { 0 };
                        let id = (h.0 as isize, sc);
                        if key.Flags & 1 == 1 {
                            pressed.remove(&id);
                        } else if pressed.insert(id) {
                            if let Ok(p) = shared.lock() {
                                let mut foreground_pid = 0;
                                GetWindowThreadProcessId(
                                    GetForegroundWindow(),
                                    Some(&mut foreground_pid),
                                );
                                if p.enabled && foreground_pid != std::process::id() {
                                    if let Some(b) = p.bindings.iter().find(|b| b.trigger == sc) {
                                        if let Ok(actions) = parse(&b.sequence) {
                                            let _ = tx.try_send(actions);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            DispatchMessageW(&msg);
        }
        let _ = DestroyWindow(hwnd);
    }
}
pub struct MacroPanel {
    live: Arc<Mutex<Profile>>,
    draft: Profile,
    hwnd: Option<isize>,
    selected: u16,
    text: String,
    pending: Option<mpsc::Receiver<Result<String>>>,
    message: Arc<Mutex<String>>,
}
impl MacroPanel {
    pub fn new() -> Self {
        let (draft, msg) = match load() {
            Ok(p) => (p, String::new()),
            Err(e) => (
                Profile::default(),
                format!("保存済みマクロを開けません。{e}"),
            ),
        };
        let mut panel = Self {
            live: Arc::new(Mutex::new(draft.clone())),
            draft,
            hwnd: None,
            selected: 0x58,
            text: String::new(),
            pending: None,
            message: Arc::new(Mutex::new(msg)),
        };
        panel.select();
        if panel.draft.enabled {
            if let Err(e) = panel.start() {
                panel.msg(e);
            }
        }
        panel
    }
    fn select(&mut self) {
        self.text = self
            .draft
            .bindings
            .iter()
            .find(|b| b.trigger == self.selected)
            .map_or_else(String::new, |b| b.sequence.clone());
    }
    fn msg(&self, s: String) {
        if let Ok(mut m) = self.message.lock() {
            *m = s;
        }
    }
    fn start(&mut self) -> Result<()> {
        if self.hwnd.is_some() {
            return Ok(());
        }
        let (tx, rx) = mpsc::channel();
        let cfg = self.live.clone();
        let status = self.message.clone();
        thread::spawn(move || listener(cfg, tx, status));
        self.hwnd = Some(rx.recv().map_err(|e| e.to_string())??);
        Ok(())
    }
    fn stop(&mut self) {
        if let Some(hwnd) = self.hwnd.take() {
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as _)), WM_APP + 1, WPARAM(0), LPARAM(0));
            }
        }
    }
    fn store(&mut self, next: Profile) -> Result<()> {
        if self.draft != load()? {
            return Err("別の画面でマクロが変更されました。Prism Hubを開き直してください。".into());
        }
        if next.enabled {
            self.start()?;
        }
        save(&next)?;
        *self.live.lock().map_err(|e| e.to_string())? = next.clone();
        if !next.enabled {
            self.stop();
        }
        self.draft = next;
        self.select();
        Ok(())
    }
    fn persist(&mut self, p: Profile) {
        match self.store(p) {
            Ok(()) => self.msg("このPCに保存しました。".into()),
            Err(e) => self.msg(e),
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn receive(&mut self) {
        if let Some(rx) = &self.pending {
            let message = match rx.try_recv() {
                Ok(Ok(msg)) | Ok(Err(msg)) => msg,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => "保存結果を確認できませんでした。".into(),
            };
            self.pending = None;
            self.msg(message);
        }
    }

    fn save_onboard(&mut self, ctx: egui::Context) {
        let actions = match parse(&self.text) {
            Ok(actions) => actions,
            Err(e) => {
                self.msg(e);
                return;
            }
        };
        let scan = self.selected;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.msg("キーボードに保存中…".into());
        thread::spawn(move || {
            let _ = tx.send(onboard::save(scan, &actions));
            ctx.request_repaint();
        });
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading("マクロの編集");
            ui.label("開始キー");
            let previous = self.selected;
            egui::ComboBox::from_id_salt("macro-trigger")
                .selected_text(
                    KEYS.iter()
                        .find(|k| k.scan == previous)
                        .map_or("選択", |k| k.label),
                )
                .show_ui(ui, |ui| {
                    for key in KEYS.iter().filter(|k| k.scan != 0) {
                        let used = self.draft.bindings.iter().any(|b| b.trigger == key.scan);
                        ui.selectable_value(
                            &mut self.selected,
                            key.scan,
                            if used {
                                format!("{}（PCに保存済み）", key.label)
                            } else {
                                key.label.into()
                            },
                        );
                    }
                });
            if self.selected != previous {
                self.select();
            }
            hint(
                ui,
                "選んだキーにPC側の登録がある場合は、その操作を表示します。",
            );
            ui.label("実行する操作");
            ui.add(
                egui::TextEdit::singleline(&mut self.text)
                    .background_color(egui::Color32::from_rgb(229, 240, 253))
                    .margin(egui::Margin::symmetric(10, 8))
                    .desired_width(ui.available_width())
                    .hint_text("例：Ctrl+C, 150ms, Ctrl+V"),
            );
            hint(ui,"操作の区切りは半角のカンマ、同時押しは＋（半角）です。150msと書くと次の入力まで0.15秒待ちます。");
            if ui
                .add_enabled(
                    !self.text.trim().is_empty(),
                    crate::Control::new("キーボード本体に保存", Some(crate::Material::Coral)),
                )
                .clicked()
            {
                self.save_onboard(ui.ctx().clone());
            }
            hint(ui,"記録済みのキーを更新します。元のキー入力がマクロに置き換わり、Prism Hubの終了後も使えます。");
            if let Ok(msg) = self.message.lock() {
                if !msg.is_empty() {
                    ui.label(crate::text(msg.as_str(), 14., crate::BLUE));
                }
            }
            ui.collapsing("新しい開始キーを本体に登録する", |ui| {
                ui.label("本体モードで上部の鍵ボタンを2秒長押しし、Mランプが白く点滅したら離します。記録するキーを押して離し、鍵ボタンを短く1回押してから開始キーを押します。");
                hint(ui,"登録後は上の操作列を編集できます。本体の割り当てを解除するには、同じ手順で何も記録せずに開始キーを指定します。");
            });
        });
        ui.add_space(6.);
        glass(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut enabled = self.draft.enabled;
            if ui
                .checkbox(&mut enabled, "PC側のマクロを有効にする")
                .changed()
            {
                let mut p = self.draft.clone();
                p.enabled = enabled;
                let text = self.text.clone();
                self.persist(p);
                self.text = text;
            }
            hint(
                ui,
                "Prism Hubの起動中に動きます。PC側のマクロでは元のキー入力も送られます。",
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.text.trim().is_empty(), pill("このPCに保存", true))
                    .clicked()
                {
                    match parse(&self.text) {
                        Err(e) => self.msg(e),
                        Ok(_) => {
                            let mut p = self.draft.clone();
                            p.bindings.retain(|b| b.trigger != self.selected);
                            p.bindings.push(Binding {
                                trigger: self.selected,
                                sequence: self.text.clone(),
                            });
                            self.persist(p);
                        }
                    }
                }
                if ui
                    .add_enabled(
                        self.draft
                            .bindings
                            .iter()
                            .any(|b| b.trigger == self.selected),
                        pill("PCの割り当てを解除", false),
                    )
                    .clicked()
                {
                    let mut p = self.draft.clone();
                    p.bindings.retain(|b| b.trigger != self.selected);
                    self.persist(p);
                }
            });
            hint(
                ui,
                "選択したキーの操作をこのPCに保存、またはPC側の登録を解除します。",
            );
        });
    }
}
impl Drop for MacroPanel {
    fn drop(&mut self) {
        if let Ok(mut p) = self.live.lock() {
            p.enabled = false;
        }
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as _)), WM_APP + 1, WPARAM(0), LPARAM(0));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "captures the emitted F24 in a temporary Windows hotkey registration"]
    fn windows_playback() {
        unsafe {
            let id = 151;
            RegisterHotKey(None, id, MOD_NOREPEAT, u32::from(VK_F24.0)).unwrap();
            let sc = MapVirtualKeyW(u32::from(VK_F24.0), MAPVK_VK_TO_VSC_EX) as u16;
            let p = Arc::new(Mutex::new(Profile {
                enabled: true,
                bindings: vec![],
            }));
            let result = if sc == 0 {
                Err("F24のコードがありません。".into())
            } else {
                play(&[Action::Chord(vec![sc])], &p)
            };
            let mut m = MSG::default();
            let mut captured = false;
            for _ in 0..30 {
                if PeekMessageW(&mut m, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool()
                    && m.wParam.0 == id as usize
                {
                    captured = true;
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            UnregisterHotKey(None, id).unwrap();
            result.unwrap();
            assert!(captured);
        }
    }
    #[test]
    #[ignore = "checks the K70 raw input path and listener registration without emitting keystrokes"]
    fn real_keyboard_listener() {
        unsafe {
            let mut n = 0;
            let size = size_of::<RAWINPUTDEVICELIST>() as u32;
            assert_ne!(GetRawInputDeviceList(None, &mut n, size), u32::MAX);
            let mut devices = vec![RAWINPUTDEVICELIST::default(); n as usize];
            let count = GetRawInputDeviceList(Some(devices.as_mut_ptr()), &mut n, size);
            assert_ne!(count, u32::MAX);
            assert!(devices[..count as usize]
                .iter()
                .any(|d| d.dwType.0 == 1 && is_k70(d.hDevice)));
            let (tx, rx) = mpsc::channel();
            let t = thread::spawn(move || {
                listener(
                    Arc::new(Mutex::new(Profile::default())),
                    tx,
                    Arc::new(Mutex::new(String::new())),
                )
            });
            let hwnd = rx.recv_timeout(Duration::from_secs(3)).unwrap().unwrap();
            PostMessageW(Some(HWND(hwnd as _)), WM_APP + 1, WPARAM(0), LPARAM(0)).unwrap();
            t.join().unwrap();
        }
    }
    #[test]
    fn sequence_and_device_filter() {
        assert_eq!(
            parse("Ctrl+C, 150ms, Ctrl+V").unwrap(),
            [
                Action::Chord(vec![29, 46]),
                Action::Wait(150),
                Action::Chord(vec![29, 47])
            ]
        );
        assert!(parse("Ctrl+Typo").is_err());
        assert!(matches_path(r"\\?\HID#VID_1B1C&PID_1BC0&MI_00#foo"));
        assert!(!matches_path(r"\\?\HID#VID_1B1C&PID_1BC1&MI_00#foo"));
    }
    #[test]
    fn extended_key_release() {
        let i = make_input(0x148, true);
        unsafe {
            assert_eq!(i.Anonymous.ki.wScan, 0x48);
            assert!(i
                .Anonymous
                .ki
                .dwFlags
                .contains(KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP | KEYEVENTF_SCANCODE));
        }
    }
}
