// [Diubah oleh Gemini - 2026-12-10] Utilitas Desktop Pro & Sistem Native: Launcher Bersih + Ikon Asli, Dock Pro + Stacks + Profil Browser, Top Bar Menu Asli, Control Center WASAPI/DisplaySwitch, Photo Gallery WinRT

use lumen_core::dock::{
    BgraBitmap, BrowserProfileBadge, DisplayProjectionMode, DockAppItem, DownloadStackEntry,
    RecycleBinStats,
};
use lumen_core::navigation::LauncherAppItem;
use std::collections::HashMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_H,
    VK_LWIN,
};
use windows::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHGetFileInfoW, SHQueryRecycleBinW, ShellExecuteW, SHERB_NOCONFIRMATION,
    SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHQUERYRBINFO,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, FindWindowW, GetForegroundWindow, GetIconInfo, GetMenu,
    GetMenuItemCount, GetMenuStringW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    PostMessageW, SendMessageTimeoutW, SetForegroundWindow, ShowWindow, HICON, ICONINFO, ICON_BIG,
    MF_BYPOSITION, SMTO_ABORTIFHUNG, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
    WM_CLOSE, WM_GETICON,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn is_junk_shortcut_name(low: &str) -> bool {
    const BLOCKED: &[&str] = &[
        "administrative tools",
        "windows tools",
        "uninstall",
        "readme",
        "help",
        "documentation",
        "manual",
        "website",
        "release notes",
        "narrator",
        "magnifier",
        "odbc",
        "recovery",
        "steps recorder",
        "character map",
        "live captions",
        "voice access",
        "on-screen keyboard",
        "speech recognition",
        "reference",
        "license",
        "eula",
        "changelog",
        "debug",
        "repair",
    ];
    BLOCKED.iter().any(|k| low.contains(k))
}

/// Memindai pintasan `.lnk` bersih dari Start Menu (User & Common) + Desktop untuk Launcher berikon asli.
pub fn scan_start_menu_apps(limit: usize) -> Vec<LauncherAppItem> {
    let mut dirs = Vec::new();
    if let Some(up) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(&up).join("Desktop"));
    }
    if let Some(pub_dir) = std::env::var_os("PUBLIC") {
        dirs.push(PathBuf::from(pub_dir).join("Desktop"));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        dirs.push(
            PathBuf::from(ad)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        dirs.push(
            PathBuf::from(pd)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    let mut items = Vec::new();
    for dir in dirs {
        collect_lnk(&dir, 2, &mut items, limit * 3);
    }
    items.sort_by_key(|a| a.name.to_lowercase());
    items.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    items.truncate(limit);
    items
}

fn collect_lnk(dir: &Path, depth: u8, out: &mut Vec<LauncherAppItem>, cap: usize) {
    if depth == 0 || out.len() >= cap || !dir.is_dir() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        if out.len() >= cap {
            break;
        }
        let p = ent.path();
        if p.is_dir() {
            let folder_low = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if folder_low.contains("administrative")
                || folder_low.contains("accessibility")
                || folder_low.contains("maintenance")
                || folder_low.contains("startup")
            {
                continue;
            }
            collect_lnk(&p, depth - 1, out, cap);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let low = name.to_lowercase();
            if !name.is_empty() && !is_junk_shortcut_name(&low) {
                let path_str = p.to_string_lossy().into_owned();
                let icon = extract_cached_file_icon(&path_str);
                out.push(LauncherAppItem {
                    name,
                    path: path_str,
                    icon,
                });
            }
        }
    }
}

pub fn launch_path(target: &str) -> bool {
    let h = HSTRING::from(target);
    let ret = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(h.as_ptr()),
            PCWSTR::null(),
            None,
            SW_SHOWNORMAL,
        )
    };
    (ret.0 as isize) > 32
}

/// Mengaktifkan jendela aplikasi atau meluncurkan target dari Bottom Dock.
pub fn activate_dock_item(hwnd_raw: usize, target: &str) {
    if hwnd_raw != 0 {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
    if !target.is_empty() {
        let _ = launch_path(target);
    }
}

pub fn minimize_hwnd(hwnd_raw: usize) {
    if hwnd_raw != 0 {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        }
    }
}

pub fn close_hwnd(hwnd_raw: usize) {
    if hwnd_raw != 0 {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Mengumpulkan daftar aplikasi tersemat (termasuk pin kustom user) + jendela desktop berjalan beserta ikon asli Windows (`HICON` -> BGRA) untuk Bottom Dock ala macOS.
pub fn enumerate_dock_items(extra_pinned: &[String]) -> Vec<DockAppItem> {
    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let explorer_exe = format!("{win_dir}\\explorer.exe");
    let notepad_exe = format!("{win_dir}\\System32\\notepad.exe");
    let calc_exe = format!("{win_dir}\\System32\\calc.exe");
    let cmd_exe = format!("{win_dir}\\System32\\cmd.exe");

    let mut items = vec![
        DockAppItem {
            id: "pin-explorer".into(),
            name: "Explorer".into(),
            target: "explorer.exe".into(),
            hwnd: 0,
            running: true,
            pinned: true,
            accent_hex: 0x0A84FF,
            icon: extract_cached_file_icon(&explorer_exe),
        },
        DockAppItem {
            id: "pin-terminal".into(),
            name: "Terminal".into(),
            target: "wt.exe".into(),
            hwnd: 0,
            running: false,
            pinned: true,
            accent_hex: 0x30D158,
            icon: extract_cached_file_icon(&cmd_exe),
        },
        DockAppItem {
            id: "pin-notepad".into(),
            name: "Notepad".into(),
            target: "notepad.exe".into(),
            hwnd: 0,
            running: false,
            pinned: true,
            accent_hex: 0xFF9F0A,
            icon: extract_cached_file_icon(&notepad_exe),
        },
        DockAppItem {
            id: "pin-calc".into(),
            name: "Kalkulator".into(),
            target: "calc.exe".into(),
            hwnd: 0,
            running: false,
            pinned: true,
            accent_hex: 0xBF5AF2,
            icon: extract_cached_file_icon(&calc_exe),
        },
    ];

    for (i, pin_target) in extra_pinned.iter().enumerate() {
        let trimmed = pin_target.trim();
        if trimmed.is_empty()
            || items
                .iter()
                .any(|x| x.target.eq_ignore_ascii_case(trimmed) || x.name.eq_ignore_ascii_case(trimmed))
        {
            continue;
        }
        let name = Path::new(trimmed)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(trimmed)
            .to_string();
        items.push(DockAppItem {
            id: format!("pin-user-{i}"),
            name,
            target: trimmed.to_string(),
            hwnd: 0,
            running: false,
            pinned: true,
            accent_hex: 0x64D2FF,
            icon: extract_cached_file_icon(trimmed),
        });
    }

    let mut running: Vec<(usize, String)> = Vec::new();
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 128];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 2 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if !title.starts_with("Lumen Notch")
                && title != "Program Manager"
                && title != "Windows Input Experience"
            {
                let vec = &mut *(lparam.0 as *mut Vec<(usize, String)>);
                if vec.len() < 8 {
                    vec.push((hwnd.0 as usize, title));
                }
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut running as *mut _ as isize));
    }

    const PALETTE: [u32; 5] = [0x0A84FF, 0x30D158, 0xFF9F0A, 0xFF453A, 0x64D2FF];
    for (idx, (hwnd_raw, title)) in running.into_iter().take(6).enumerate() {
        let short = title
            .rsplit(" - ")
            .next()
            .unwrap_or(&title)
            .trim()
            .chars()
            .take(14)
            .collect::<String>();
        if short.is_empty() {
            continue;
        }
        let hwnd_obj = HWND(hwnd_raw as *mut core::ffi::c_void);
        let mut pid = 0u32;
        unsafe {
            let _ = GetWindowThreadProcessId(hwnd_obj, Some(&mut pid));
        }
        let target = query_process_path(pid).unwrap_or_default();
        let icon = extract_hwnd_icon_bgra(hwnd_obj);
        items.push(DockAppItem {
            id: format!("win-{hwnd_raw}"),
            name: short,
            target,
            hwnd: hwnd_raw,
            running: true,
            pinned: false,
            accent_hex: PALETTE[idx % PALETTE.len()],
            icon,
        });
    }
    items
}

/// Deteksi jendela panggilan masuk WhatsApp Desktop (untuk HUD Terima/Tolak di Notch).
pub fn detect_whatsapp_incoming_call() -> Option<String> {
    let mut found: Option<String> = None;
    unsafe extern "system" fn wa_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 160];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 4 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            let low = title.to_lowercase();
            if low.contains("whatsapp")
                && (low.contains("incoming")
                    || low.contains("panggilan masuk")
                    || low.contains("voice call")
                    || low.contains("video call"))
            {
                let slot = &mut *(lparam.0 as *mut Option<String>);
                *slot = Some(title);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(wa_cb), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

/// Membaca / mengatur Master Volume WASAPI (0..=100%).
pub fn get_master_volume_pct() -> Option<u8> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let scalar = vol.GetMasterVolumeLevelScalar().ok()?;
        Some((scalar * 100.0).round().clamp(0.0, 100.0) as u8)
    }
}

pub fn step_master_volume(delta_pct: i8) -> Option<u8> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let cur = vol.GetMasterVolumeLevelScalar().ok()?;
        let next = (cur + (f32::from(delta_pct) / 100.0)).clamp(0.0, 1.0);
        let _ = vol.SetMasterVolumeLevelScalar(next, std::ptr::null());
        Some((next * 100.0).round() as u8)
    }
}

pub fn set_master_volume_pct(pct: u8) -> Option<u8> {
    let clamped = pct.min(100);
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let scalar = f32::from(clamped) / 100.0;
        let _ = vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
        Some(clamped)
    }
}

/// Mengubah proyeksi multi-layar Windows lewat `DisplaySwitch.exe` resmi (0 dependensi tambahan).
pub fn set_display_projection(mode: DisplayProjectionMode) -> bool {
    Command::new("DisplaySwitch.exe")
        .arg(mode.displayswitch_arg())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_ok()
}

pub fn restart_pc() {
    let _ = Command::new("shutdown.exe")
        .args(["/r", "/t", "2"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// Mengatur kecerahan panel internal Windows via WMI `WmiMonitorBrightnessMethods`.
pub fn set_monitor_brightness(pct: u8) -> bool {
    let clamped = pct.clamp(10, 100);
    let cmd = format!(
        "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{clamped})"
    );
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Aksi Control Center Cepat (Kunci PC, Tidur, Night Light / Wi-Fi Settings, Kamera, Dikte).
pub fn lock_workstation() {
    let _ = Command::new("rundll32.exe")
        .args(["user32.dll,LockWorkStation"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn sleep_pc() {
    let _ = Command::new("rundll32.exe")
        .args(["powrprof.dll,SetSuspendState", "0,1,0"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn open_ms_settings(uri: &str) {
    let _ = launch_path(uri);
}

/// Membuka Cermin Kamera cepat memakai aplikasi Windows Camera lokal (0 rekam otomatis).
pub fn open_camera_mirror() {
    let _ = launch_path("microsoft.windows.camera:");
}

/// Memicu dikte suara Windows (`Win+H`) dengan aman.
pub fn trigger_voice_dictation() {
    unsafe {
        let inputs = [
            key_ev(VK_LWIN, false),
            key_ev(VK_H, false),
            key_ev(VK_H, true),
            key_ev(VK_LWIN, true),
        ];
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn key_ev(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Pengelola aman sembunyikan/pulihkan Taskbar Windows untuk Bottom Dock ala macOS
/// (menulis `taskbar-restore.txt` + otomatis memulihkan taskbar saat Drop atau crash recovery).
pub struct TaskbarGuard {
    marker_path: PathBuf,
    hidden: bool,
}

impl TaskbarGuard {
    pub fn default_marker() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen").join("taskbar-restore.txt")
    }

    pub fn new(marker_path: PathBuf) -> Self {
        let mut g = Self {
            marker_path,
            hidden: false,
        };
        if g.marker_path.is_file() {
            g.set_hidden(false);
        }
        g
    }

    pub fn set_hidden(&mut self, hide: bool) {
        if hide == self.hidden && !self.marker_path.is_file() {
            return;
        }
        unsafe {
            if let Ok(tb) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
                let _ = ShowWindow(tb, if hide { SW_HIDE } else { SW_SHOW });
            }
            if let Ok(sec) = FindWindowW(w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
                let _ = ShowWindow(sec, if hide { SW_HIDE } else { SW_SHOW });
            }
        }
        self.hidden = hide;
        if hide {
            if let Some(p) = self.marker_path.parent() {
                let _ = fs::create_dir_all(p);
            }
            let _ = fs::write(&self.marker_path, b"restore");
        } else {
            let _ = fs::remove_file(&self.marker_path);
        }
    }
}

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        if self.hidden || self.marker_path.is_file() {
            self.set_hidden(false);
        }
    }
}

/// Pemulihan darurat sinkron Taskbar & Shell Windows (dipanggil dari panic hook, hotkey `Ctrl+Alt+Shift+E`, atau `--recover-shell`).
/// Mengembalikan visibilitas `Shell_TrayWnd`/`Shell_SecondaryTrayWnd` dan meluncurkan `explorer.exe` jika shell desktop tidak aktif.
pub fn restore_taskbar_and_shell_now() {
    let mut tray_exists = false;
    unsafe {
        if let Ok(tb) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            tray_exists = true;
            let _ = ShowWindow(tb, SW_SHOW);
        }
        if let Ok(sec) = FindWindowW(w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            let _ = ShowWindow(sec, SW_SHOW);
        }
    }
    let _ = fs::remove_file(TaskbarGuard::default_marker());
    if !tray_exists {
        let _ = std::process::Command::new("explorer.exe").spawn();
    }
}

// ---------- Ekstraktor Ikon Windows Asli (`HICON` -> Premultiplied BGRA8) ----------

fn icon_cache() -> &'static Mutex<HashMap<String, Option<Arc<BgraBitmap>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<BgraBitmap>>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn extract_cached_file_icon(path: &str) -> Option<Arc<BgraBitmap>> {
    if path.is_empty() {
        return None;
    }
    let key = path.to_ascii_lowercase();
    if let Ok(map) = icon_cache().lock() {
        if let Some(cached) = map.get(&key) {
            return cached.clone();
        }
    }
    let extracted = extract_file_icon_raw(path).map(Arc::new);
    if let Ok(mut map) = icon_cache().lock() {
        if map.len() > 160 {
            map.clear();
        }
        map.insert(key, extracted.clone());
    }
    extracted
}

fn extract_file_icon_raw(path: &str) -> Option<BgraBitmap> {
    let hpath = HSTRING::from(path);
    let mut sfi = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR(hpath.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if res == 0 || sfi.hIcon.is_invalid() {
        return None;
    }
    let bmp = hicon_to_bgra(sfi.hIcon);
    unsafe {
        let _ = DestroyIcon(sfi.hIcon);
    }
    bmp
}

fn extract_hwnd_icon_bgra(hwnd: HWND) -> Option<Arc<BgraBitmap>> {
    // 1. Coba path exe proses (ter-cache dan paling tajam)
    let mut pid = 0u32;
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid != 0 {
        if let Some(exe_path) = query_process_path(pid) {
            if let Some(ic) = extract_cached_file_icon(&exe_path) {
                return Some(ic);
            }
        }
    }
    // 2. Fallback WM_GETICON
    let mut result = 0usize;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            WPARAM(ICON_BIG as usize),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            60,
            Some(&mut result),
        )
    };
    if ok.0 != 0 && result != 0 {
        let hicon = HICON(result as *mut core::ffi::c_void);
        if let Some(b) = hicon_to_bgra(hicon) {
            return Some(Arc::new(b));
        }
    }
    None
}

fn query_process_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if ok && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

fn hicon_to_bgra(hicon: HICON) -> Option<BgraBitmap> {
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(hicon, &mut info).is_err() {
            return None;
        }
        let hbm_color = info.hbmColor;
        let hbm_mask = info.hbmMask;
        let result = if !hbm_color.is_invalid() {
            let mut bm = BITMAP::default();
            let got = GetObjectW(
                hbm_color.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&mut bm as *mut BITMAP).cast()),
            );
            if got > 0 && bm.bmWidth > 0 && bm.bmHeight > 0 {
                let w = bm.bmWidth as u32;
                let h = bm.bmHeight as u32;
                let mut bi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w as i32,
                        biHeight: -(h as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
                let hdc_screen = GetDC(None);
                let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
                let lines = GetDIBits(
                    hdc_mem,
                    hbm_color,
                    0,
                    h,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut bi,
                    DIB_RGB_COLORS,
                );
                let _ = DeleteDC(hdc_mem);
                let _ = ReleaseDC(None, hdc_screen);
                if lines > 0 {
                    // Cek apakah ada kanal alpha; bila semua 0 (ikon 24-bit lama), set alpha=255 untuk piksel non-hitam
                    let has_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
                    for px in pixels.as_chunks_mut::<4>().0 {
                        if !has_alpha {
                            px[3] = if px[0] != 0 || px[1] != 0 || px[2] != 0 { 255 } else { 0 };
                        }
                        let a = u16::from(px[3]);
                        px[0] = ((u16::from(px[0]) * a) / 255) as u8;
                        px[1] = ((u16::from(px[1]) * a) / 255) as u8;
                        px[2] = ((u16::from(px[2]) * a) / 255) as u8;
                    }
                    Some(BgraBitmap { width: w, height: h, pixels })
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        if !hbm_color.is_invalid() {
            let _ = DeleteObject(hbm_color.into());
        }
        if !hbm_mask.is_invalid() {
            let _ = DeleteObject(hbm_mask.into());
        }
        result
    }
}

/// Membaca nama aplikasi & judul jendela aktif di latar depan (untuk macOS Top Menu Bar).
pub fn get_active_foreground_app() -> (String, String) {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return ("Desktop".to_string(), String::new());
        }
        let mut tbuf = [0u16; 160];
        let tlen = GetWindowTextW(hwnd, &mut tbuf);
        let title = if tlen > 0 {
            String::from_utf16_lossy(&tbuf[..tlen as usize])
        } else {
            String::new()
        };
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let app = query_process_path(pid)
            .and_then(|p| {
                Path::new(&p)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Desktop".to_string());
        if app.eq_ignore_ascii_case("lumen-notch") || app.eq_ignore_ascii_case("lumen") {
            return ("Lumen".to_string(), title);
        }
        (app, title)
    }
}

pub fn open_downloads_folder() {
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let dl = PathBuf::from(home).join("Downloads");
        let _ = launch_path(&dl.to_string_lossy());
    }
}

pub fn open_recycle_bin() {
    let _ = launch_path("shell:RecycleBinFolder");
}

/// Membaca daftar berkas terbaru dari folder Downloads untuk popup Stack Dock.
pub fn list_recent_downloads(limit: usize) -> Vec<DownloadStackEntry> {
    let Some(home) = std::env::var_os("USERPROFILE") else {
        return Vec::new();
    };
    let dl = PathBuf::from(home).join("Downloads");
    let Ok(rd) = fs::read_dir(&dl) else {
        return Vec::new();
    };
    let mut entries: Vec<(std::time::SystemTime, DownloadStackEntry)> = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_file() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty()
            || name.starts_with('.')
            || name.eq_ignore_ascii_case("desktop.ini")
            || name.ends_with(".tmp")
        {
            continue;
        }
        let Ok(meta) = ent.metadata() else { continue };
        let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        entries.push((
            mtime,
            DownloadStackEntry {
                name,
                path: p.to_string_lossy().into_owned(),
                size_bytes: meta.len(),
            },
        ));
    }
    entries.sort_by_key(|a| std::cmp::Reverse(a.0));
    entries.into_iter().take(limit).map(|(_, e)| e).collect()
}

/// Membaca jumlah berkas & ukuran total Recycle Bin Windows secara native (`SHQueryRecycleBinW`).
pub fn query_recycle_bin() -> RecycleBinStats {
    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        if SHQueryRecycleBinW(PCWSTR::null(), &mut info).is_ok() {
            RecycleBinStats {
                item_count: info.i64NumItems.max(0) as u64,
                total_bytes: info.i64Size.max(0) as u64,
            }
        } else {
            RecycleBinStats::default()
        }
    }
}

/// Mengosongkan Recycle Bin secara langsung (dipicu eksplisit oleh tombol Kosongkan dari pengguna).
pub fn empty_recycle_bin() -> bool {
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
        .is_ok()
    }
}

/// Membaca HANYA nama profil (`profile.info_cache`) Chrome/Edge/Brave dari `Local State` lokal.
/// 100% privat: tidak membaca cookie, sandi, atau riwayat apa pun.
pub fn read_browser_profile_badges() -> Vec<BrowserProfileBadge> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return Vec::new();
    };
    let base = PathBuf::from(local);
    let sources = [
        ("Chrome", base.join("Google\\Chrome\\User Data\\Local State")),
        ("Edge", base.join("Microsoft\\Edge\\User Data\\Local State")),
        ("Brave", base.join("BraveSoftware\\Brave-Browser\\User Data\\Local State")),
    ];
    let mut out = Vec::new();
    for (browser, path) in sources {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        if let Some(cache) = val
            .get("profile")
            .and_then(|p| p.get("info_cache"))
            .and_then(|c| c.as_object())
        {
            for info in cache.values().take(2) {
                if let Some(name) = info.get("name").and_then(|n| n.as_str()) {
                    let clean = name.trim();
                    if !clean.is_empty() {
                        out.push(BrowserProfileBadge {
                            browser: browser.to_string(),
                            profile_name: clean.to_string(),
                        });
                    }
                }
            }
        }
    }
    out.truncate(4);
    out
}

/// Membaca item bar menu Win32 asli (`GetMenu`/`GetMenuStringW`) dari jendela latar depan untuk Top Menu Bar ala macOS.
pub fn get_foreground_window_menus() -> Vec<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return Vec::new();
        }
        let hmenu = GetMenu(hwnd);
        if hmenu.0.is_null() {
            return Vec::new();
        }
        let count = GetMenuItemCount(Some(hmenu)).clamp(0, 6);
        let mut out = Vec::new();
        for i in 0..count {
            let mut buf = [0u16; 64];
            let len = GetMenuStringW(hmenu, i as u32, Some(&mut buf), MF_BYPOSITION);
            if len > 0 {
                let raw = String::from_utf16_lossy(&buf[..len as usize]);
                let clean = raw.replace('&', "").trim().to_string();
                if !clean.is_empty() {
                    out.push(clean);
                }
            }
        }
        out
    }
}

/// Memuat 1 foto terbaru dari `%USERPROFILE%\Pictures` (termasuk `Screenshots`) untuk Widget Galeri Foto via WinRT `BitmapDecoder`.
pub fn load_latest_user_photo_bgra(max_dim: u32) -> Option<Arc<BgraBitmap>> {
    let home = std::env::var_os("USERPROFILE")?;
    let pic_root = PathBuf::from(home).join("Pictures");
    let dirs = [
        pic_root.clone(),
        pic_root.join("Screenshots"),
        pic_root.join("Camera Roll"),
    ];
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            let ext_ok = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| {
                    e.eq_ignore_ascii_case("jpg")
                        || e.eq_ignore_ascii_case("jpeg")
                        || e.eq_ignore_ascii_case("png")
                });
            if !ext_ok {
                continue;
            }
            let Ok(meta) = ent.metadata() else { continue };
            if meta.len() == 0 || meta.len() > 16 * 1024 * 1024 {
                continue;
            }
            let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(bt, _)| mtime > *bt) {
                best = Some((mtime, p));
            }
        }
    }
    let (_, path) = best?;
    let raw = fs::read(&path).ok()?;
    let stream = InMemoryRandomAccessStream::new().ok()?;
    let writer = DataWriter::CreateDataWriter(&stream).ok()?;
    writer.WriteBytes(&raw).ok()?;
    writer.StoreAsync().ok()?.join().ok()?;
    writer.FlushAsync().ok()?.join().ok()?;
    stream.Seek(0).ok()?;

    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.join().ok()?;
    let pw = decoder.PixelWidth().ok()?.max(1);
    let ph = decoder.PixelHeight().ok()?.max(1);
    let ratio = (f32::from(max_dim as u16) / (pw.max(ph) as f32)).min(1.0);
    let tw = ((pw as f32) * ratio).round().max(16.0) as u32;
    let th = ((ph as f32) * ratio).round().max(16.0) as u32;
    let tf = BitmapTransform::new().ok()?;
    let _ = tf.SetScaledWidth(tw);
    let _ = tf.SetScaledHeight(th);
    let data = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &tf,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )
        .ok()?
        .join()
        .ok()?;
    let pixels = data.DetachPixelData().ok()?.to_vec();
    let bmp = BgraBitmap {
        width: tw,
        height: th,
        pixels,
    };
    if bmp.is_valid() {
        Some(Arc::new(bmp))
    } else {
        None
    }
}

// ---------- Autostart Windows (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) ----------

const RUN_KEY_PATH: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("Lumen");

pub fn is_start_with_windows_enabled() -> bool {
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, Some(0), KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut typ = windows::Win32::System::Registry::REG_VALUE_TYPE::default();
        let mut len = 0u32;
        let exists = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, Some(&mut typ), None, Some(&mut len)).is_ok()
            && len > 2;
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_start_with_windows(enable: bool) -> Result<(), String> {
    unsafe {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, Some(0), KEY_WRITE, &mut hkey)
            .ok()
            .map_err(|e| format!("Gagal buka registry Run: {e}"))?;
        let res = if enable {
            let _ = RegDeleteValueW(hkey, w!("MacBookNotch"));
            let exe = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();
            let quoted = format!("\"{exe}\"");
            let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
            RegSetValueExW(hkey, RUN_VALUE_NAME, Some(0), REG_SZ, Some(bytes))
                .ok()
                .map_err(|e| format!("Gagal tulis autostart: {e}"))
        } else {
            let _ = RegDeleteValueW(hkey, RUN_VALUE_NAME);
            let _ = RegDeleteValueW(hkey, w!("MacBookNotch"));
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        res
    }
}
