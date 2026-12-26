//! Native notification icon. Its lifetime ends before the owner HWND is destroyed.
use crate::config::Language;
pub enum Action {
    Open,
    Through,
    Exit,
}
use std::{ptr::null, sync::OnceLock};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub const CALLBACK: u32 = WM_APP + 22;
pub const EVENT: u32 = WM_APP + 20;
pub const RESTORE: u32 = WM_APP + 21;
pub const RETRY: usize = 202;
const ID: u32 = 1;
static CREATED: OnceLock<u32> = OnceLock::new();

pub fn taskbar_created(msg: u32) -> bool {
    msg != 0 && CREATED.get() == Some(&msg)
}

pub const ICON_RESOURCE: *const u16 = 101usize as *const u16;

fn embedded_icon() -> HICON {
    // SAFETY: integer resource in this module. Without LR_SHARED we own the returned icon.
    unsafe {
        LoadImageW(
            GetModuleHandleW(null()),
            ICON_RESOURCE,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        )
    }
}

// A mint pulse on a dark tile, drawn at icon size without a file or font dependency.
fn pulse_icon() -> HICON {
    let mut pixels = [0u32; 32 * 32];
    let mut mask = [0xffu8; 32 * 4];
    let points = [(3, 17), (9, 17), (13, 6), (19, 26), (23, 14), (29, 14)];
    for y in 0..32i32 {
        for x in 0..32i32 {
            let dx = (x - x.clamp(8, 23)).abs();
            let dy = (y - y.clamp(8, 23)).abs();
            if dx * dx + dy * dy > 64 {
                continue;
            }
            let pulse = points.windows(2).any(|p| {
                let (a, b) = p[0];
                let (u, v) = (p[1].0 - a, p[1].1 - b);
                let t = (((x - a) * u + (y - b) * v) as f32 / (u * u + v * v) as f32).clamp(0., 1.);
                let d = (x - a) as f32 - t * u as f32;
                let e = (y - b) as f32 - t * v as f32;
                d * d + e * e <= 3.3
            });
            let i = (y * 32 + x) as usize;
            mask[i / 8] &= !(128 >> (i % 8));
            pixels[i] = if pulse { 0xff47e8b3 } else { 0xff10171b };
        }
    }
    unsafe {
        CreateIcon(
            GetModuleHandleW(null()),
            32,
            32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr().cast(),
        )
    }
}

pub struct Tray {
    data: NOTIFYICONDATAW,
    retries: u8,
}
impl Tray {
    pub fn new(h: HWND) -> Option<Self> {
        CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
        let icon = embedded_icon();
        let icon = if icon.is_null() { pulse_icon() } else { icon };
        if icon.is_null() {
            return None;
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: ID,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: CALLBACK,
            hIcon: icon,
            ..Default::default()
        };
        for (slot, ch) in data.szTip.iter_mut().zip("Rustimeter".encode_utf16()) {
            *slot = ch;
        }
        let mut tray = Self { data, retries: 0 };
        tray.restore();
        Some(tray)
    }
    pub fn restore(&mut self) {
        self.retries = 10;
        self.retry();
    }
    pub fn retry(&mut self) {
        unsafe {
            let h = self.data.hWnd;
            if Shell_NotifyIconW(NIM_ADD, &self.data) != 0
                || Shell_NotifyIconW(NIM_MODIFY, &self.data) != 0
                || self.retries == 0
            {
                KillTimer(h, RETRY);
            } else {
                self.retries -= 1;
                SetTimer(h, RETRY, 2000, None);
            }
        }
    }
    pub fn action(&self, event: u32, language: Language, through: bool) -> Option<Action> {
        match event {
            WM_LBUTTONUP => Some(Action::Open),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu(self.data.hWnd, language, through),
            _ => None,
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.data.hWnd, RETRY);
            Shell_NotifyIconW(NIM_DELETE, &self.data);
            DestroyIcon(self.data.hIcon);
        }
    }
}

fn menu(h: HWND, lang: Language, through: bool) -> Option<Action> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        let append = |id, flags, label: &str| {
            let title: Vec<u16> = label.encode_utf16().chain([0]).collect();
            AppendMenuW(menu, flags, id, title.as_ptr());
        };
        append(1, MF_STRING, lang.text("Abrir ajustes", "Open settings"));
        append(
            2,
            if through { MF_CHECKED } else { MF_STRING },
            lang.text("Dejar pasar clics", "Click-through"),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        append(
            3,
            MF_STRING,
            lang.text("Salir de Rustimeter", "Exit Rustimeter"),
        );
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(h);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(h, WM_NULL, 0, 0);
        match id {
            1 => Some(Action::Open),
            2 => Some(Action::Through),
            3 => Some(Action::Exit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_icon_is_valid() {
        let embedded = super::embedded_icon();
        assert!(!embedded.is_null());
        assert_ne!(unsafe { super::DestroyIcon(embedded) }, 0);
        let h = super::pulse_icon();
        assert!(!h.is_null());
        assert_ne!(unsafe { super::DestroyIcon(h) }, 0);
    }
}
