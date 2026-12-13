// [Diubah oleh Gemini - 2026-12-08] Ikon System Tray native Win32 & menu konteks (Buka/Tutup, Mode Garis Bloom, Pengaturan, Keluar)

use lumen_core::i18n::{t, TextKey};
use lumen_core::settings::Language;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, SetForegroundWindow,
    TrackPopupMenu, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RETURNCMD,
};

pub const WM_APP_TRAY: u32 = 0x8000 + 42;
pub const TRAY_CMD_TOGGLE: u32 = 1001;
pub const TRAY_CMD_HIDE_LINE: u32 = 1002;
pub const TRAY_CMD_SETTINGS: u32 = 1003;
pub const TRAY_CMD_QUIT: u32 = 1004;

pub struct TrayIcon {
    hwnd: HWND,
    uid: u32,
    added: bool,
}

impl TrayIcon {
    pub fn add(hwnd: HWND) -> Self {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY,
            ..Default::default()
        };
        let custom_icon = unsafe {
            GetModuleHandleW(None).ok().and_then(|h| {
                LoadIconW(Some(h.into()), PCWSTR::from_raw(std::ptr::without_provenance(1))).ok()
            })
        };
        if let Some(icon) = custom_icon {
            data.hIcon = icon;
        } else if let Ok(icon) = unsafe { LoadIconW(None, IDI_APPLICATION) } {
            data.hIcon = icon;
        }
        let tip_name = crate::env_bridge::active_product_name();
        let tip: Vec<u16> = tip_name.encode_utf16().collect();
        let len = tip.len().min(data.szTip.len().saturating_sub(1));
        data.szTip[..len].copy_from_slice(&tip[..len]);

        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data).as_bool() };
        Self {
            hwnd,
            uid: 1,
            added: ok,
        }
    }

    pub fn show_context_menu(hwnd: HWND, lang: Language, hidden_to_line: bool) -> Option<u32> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let s_toggle = HSTRING::from(t(lang, TextKey::TrayOpenNotch));
            let s_line = HSTRING::from(if hidden_to_line {
                t(lang, TextKey::TrayShowOverlay)
            } else {
                t(lang, TextKey::TrayHideToLine)
            });
            let s_settings = HSTRING::from(t(lang, TextKey::TraySettings));
            let s_quit = HSTRING::from(t(lang, TextKey::TrayQuit));

            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_TOGGLE as usize, &s_toggle);
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_HIDE_LINE as usize, &s_line);
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_SETTINGS as usize, &s_settings);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_QUIT as usize, &s_quit);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                Some(0),
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            if cmd.as_bool() {
                Some(cmd.0 as u32)
            } else {
                None
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: self.uid,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            }
        }
    }
}
