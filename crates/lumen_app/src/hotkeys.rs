// [Diubah oleh Gemini - 2026-12-13] Pengelola Global Hotkey Win32 (Ctrl+Alt+K Palette, Ctrl+Shift+H Mode Garis Bloom, Ctrl+Alt+Comma Pengaturan, & Ctrl+Alt+Shift+E Pemulihan Darurat)

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT,
};

pub const HK_PALETTE: i32 = 1;
pub const HK_HIDE_TO_LINE: i32 = 2;
pub const HK_SETTINGS: i32 = 3;
pub const HK_EMERGENCY_RECOVER: i32 = 4;

pub struct HotkeyGuard {
    hwnd: HWND,
    registered: Vec<i32>,
}

impl HotkeyGuard {
    pub fn register_defaults(hwnd: HWND) -> Self {
        let mut registered = Vec::new();
        // Ctrl+Alt+K: Command Palette cepat
        if try_reg(hwnd, HK_PALETTE, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'K' as u32) {
            registered.push(HK_PALETTE);
        }
        // Ctrl+Shift+H: Shortcut global Hide Overlay -> Mode Garis Bloom
        if try_reg(
            hwnd,
            HK_HIDE_TO_LINE,
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            b'H' as u32,
        ) {
            registered.push(HK_HIDE_TO_LINE);
        }
        // Ctrl+Alt+Comma: Buka Pengaturan
        if try_reg(hwnd, HK_SETTINGS, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0xBC) {
            registered.push(HK_SETTINGS);
        }
        // Ctrl+Alt+Shift+E: Pemulihan darurat Taskbar, Explorer, & Banner Notifikasi Windows
        if try_reg(
            hwnd,
            HK_EMERGENCY_RECOVER,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'E' as u32,
        ) {
            registered.push(HK_EMERGENCY_RECOVER);
        }
        Self { hwnd, registered }
    }
}

fn try_reg(hwnd: HWND, id: i32, mods: HOT_KEY_MODIFIERS, vk: u32) -> bool {
    unsafe { RegisterHotKey(Some(hwnd), id, mods, vk).is_ok() }
}

impl Drop for HotkeyGuard {
    fn drop(&mut self) {
        for &id in &self.registered {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
    }
}
