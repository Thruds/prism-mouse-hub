use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, mem::size_of};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
const CALLBACK: u32 = WM_APP + 0x52;
const SUBCLASS: usize = 0x5052;
struct Tray {
    icon: HICON,
    taskbar: u32,
    available: Cell<bool>,
    exiting: Cell<bool>,
}
unsafe fn register(hwnd: HWND, icon: HICON) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        hIcon: icon,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: CALLBACK,
        ..Default::default()
    };
    for (slot, c) in data.szTip.iter_mut().zip("Prism Hub".encode_utf16()) {
        *slot = c;
    }
    Shell_NotifyIconW(NIM_ADD, &data).as_bool()
}
pub fn install(cc: &eframe::CreationContext<'_>) {
    let Ok(window) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(w) = window.as_raw() else {
        return;
    };
    let hwnd = HWND(w.hwnd.get() as _);
    // Draw a P on a blue tile. The 1-bit AND mask makes the corners transparent.
    let mut pixels = [0u8; 16 * 16 * 4];
    let mut and_mask = [0u8; 32];
    for y in 0..16 {
        for x in 0..16 {
            let outside = (x < 2 || x > 13) && (y < 2 || y > 13);
            if outside {
                and_mask[y * 2 + x / 8] |= 128 >> (x % 8);
                continue;
            }
            let letter = (4..=5).contains(&x) && (3..=12).contains(&y)
                || (5..=10).contains(&x) && (y == 3 || y == 4 || y == 8 || y == 9)
                || (10..=11).contains(&x) && (5..=7).contains(&y);
            let i = (y * 16 + x) * 4;
            pixels[i..i + 4].copy_from_slice(if letter {
                &[255, 255, 255, 255]
            } else {
                &[189, 115, 35, 255]
            });
        }
    }
    unsafe {
        let Ok(icon) = CreateIcon(None, 16, 16, 1, 32, and_mask.as_ptr(), pixels.as_ptr()) else {
            return;
        };
        let state = Box::into_raw(Box::new(Tray {
            icon,
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            available: Cell::new(false),
            exiting: Cell::new(false),
        }));
        if !SetWindowSubclass(hwnd, Some(procedure), SUBCLASS, state as usize).as_bool() {
            drop(Box::from_raw(state));
            let _ = DestroyIcon(icon);
            return;
        }
        (*state).available.set(register(hwnd, icon));
    }
}
unsafe fn restore(hwnd: HWND) {
    let _ = ShowWindow(
        hwnd,
        if IsIconic(hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    let _ = SetForegroundWindow(hwnd);
}
unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    let tray = &*(data as *const Tray);
    if msg == tray.taskbar && msg != 0 {
        tray.available.set(register(hwnd, tray.icon));
        if !tray.available.get() {
            restore(hwnd);
        }
    }
    if tray.available.get()
        && !tray.exiting.get()
        && (msg == WM_CLOSE
            || (msg == WM_SYSCOMMAND && wp.0 & 0xfff0 == SC_MINIMIZE as usize)
            || (msg == WM_SIZE && wp.0 == SIZE_MINIMIZED as usize))
    {
        let _ = ShowWindow(hwnd, SW_HIDE);
        return LRESULT(0);
    }
    if msg == CALLBACK && wp.0 == 1 {
        match lp.0 as u32 {
            WM_LBUTTONUP => restore(hwnd),
            WM_RBUTTONUP => {
                if let Ok(menu) = CreatePopupMenu() {
                    let _ = AppendMenuW(menu, MF_STRING, 1, w!("Prism Hub を開く"));
                    let _ = AppendMenuW(menu, MF_STRING, 2, w!("完全に終了"));
                    let mut p = POINT::default();
                    if GetCursorPos(&mut p).is_ok() {
                        let _ = SetForegroundWindow(hwnd);
                        let id = TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            p.x,
                            p.y,
                            None,
                            hwnd,
                            None,
                        )
                        .0;
                        if id == 1 {
                            restore(hwnd);
                        }
                        if id == 2 {
                            tray.exiting.set(true);
                            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    }
                    let _ = DestroyMenu(menu);
                }
            }
            _ => {}
        }
        return LRESULT(0);
    }
    if msg == WM_NCDESTROY {
        let id = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &id);
        let _ = RemoveWindowSubclass(hwnd, Some(procedure), SUBCLASS);
        let _ = DestroyIcon(tray.icon);
        drop(Box::from_raw(data as *mut Tray));
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}
