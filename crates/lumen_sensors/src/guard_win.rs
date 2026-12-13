// [Diubah oleh Gemini - 2026-12-12] Watcher foreground browser nyata dengan cache domain/keyword 0-alokasi per tick & cek hosts hemat I/O (UIA omnibox throttled + tutup tab aman + Screen Time)

use chrono::{Local, Timelike};
use lumen_core::guard::{
    detect_violation, extract_domain_from_bar, extract_domain_from_title, is_browser_exe,
    is_hosts_applied, mask_match, now_ms, AlertDebouncer, BrowserLockGate, GuardAlert, GuardDoc,
    StrictCloseGate, StrictMode, ACCESS_LOCK_DURATION_MS, DEFAULT_HOSTS_PATH, HELPER_EXE_NAME,
    HELPER_INSTALL_DIR, SCHEDULED_TASK_NAME,
};
use lumen_core::screentime::{ScreenTimeDay, ScreenTimeStore};
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::{w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::StationsAndDesktops::{
    GetThreadDesktop, GetUserObjectInformationW, UOI_IO,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern,
    IUIAutomationValuePattern, UIA_ButtonControlTypeId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_InvokePatternId, UIA_SelectionItemPatternId,
    UIA_TabItemControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, LASTINPUTINFO, VIRTUAL_KEY, VK_CONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, ShowWindow, SW_MINIMIZE,
    SW_SHOWNORMAL,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Hasil satu sampel pemantauan Focus Guard + Screen Time.
#[derive(Debug, Clone, Default)]
pub struct GuardWatchUpdate {
    pub alert: Option<GuardAlert>,
    pub screen_time: Option<ScreenTimeDay>,
    pub hosts_applied: bool,
    pub helper_installed: bool,
    pub locked_remaining_secs: u64,
}

pub struct GuardRuntimeMonitor {
    uia: Option<IUIAutomation>,
    screen_time: ScreenTimeStore,
    debouncer: AlertDebouncer,
    close_gate: StrictCloseGate,
    lock_gate: BrowserLockGate,
    last_uia_at: Instant,
    last_sample_at: Instant,
    last_flush_at: Instant,
    last_hosts_check_at: Instant,
    cached_bar: Option<(isize, String, bool)>,
    cached_hosts_applied: bool,
    cached_helper_installed: bool,
    cached_blocked_set: HashSet<String>,
    cached_eff_domains: Vec<String>,
    cached_keywords: Vec<String>,
    config_dirty: bool,
}

impl Default for GuardRuntimeMonitor {
    fn default() -> Self {
        let uia = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() };
        Self {
            uia,
            screen_time: ScreenTimeStore::new(ScreenTimeStore::default_dir()),
            debouncer: AlertDebouncer::new(30_000),
            close_gate: StrictCloseGate::new(1_500),
            lock_gate: BrowserLockGate::default(),
            last_uia_at: Instant::now() - Duration::from_secs(5),
            last_sample_at: Instant::now(),
            last_flush_at: Instant::now(),
            last_hosts_check_at: Instant::now() - Duration::from_secs(300),
            cached_bar: None,
            cached_hosts_applied: false,
            cached_helper_installed: false,
            cached_blocked_set: HashSet::new(),
            cached_eff_domains: Vec::new(),
            cached_keywords: Vec::new(),
            config_dirty: true,
        }
    }
}

impl GuardRuntimeMonitor {
    /// Menandai bahwa konfigurasi `GuardDoc` berubah sehingga cache domain/kata kunci & status hosts disegarkan sekali saja.
    pub fn invalidate_config(&mut self) {
        self.config_dirty = true;
    }

    pub fn sample(&mut self, doc: &GuardDoc, screen_time_enabled: bool) -> GuardWatchUpdate {
        let now = now_ms();
        let dt_secs = self.last_sample_at.elapsed().as_secs().clamp(1, 10);
        self.last_sample_at = Instant::now();

        if self.config_dirty {
            self.cached_blocked_set = doc.effective_domain_set();
            self.cached_eff_domains = doc.effective_domains();
            self.cached_keywords = doc.effective_keywords();
            self.screen_time.set_blocked(self.cached_blocked_set.clone());
            self.last_hosts_check_at = Instant::now() - Duration::from_secs(300);
            self.config_dirty = false;
        }

        if self.last_hosts_check_at.elapsed() >= Duration::from_secs(120) {
            self.cached_helper_installed = is_helper_installed();
            self.cached_hosts_applied = std::fs::read_to_string(DEFAULT_HOSTS_PATH)
                .map(|c| is_hosts_applied(&c, doc.blocker.enabled, &self.cached_eff_domains))
                .unwrap_or(false);
            self.last_hosts_check_at = Instant::now();
        }

        let fg = unsafe { GetForegroundWindow() };
        let mut alert = None;
        if !fg.is_invalid() && (doc.blocker.enabled || screen_time_enabled) {
            let exe = foreground_exe_name(fg).unwrap_or_default();
            let title = foreground_window_title(fg);
            let browser = is_browser_exe(&exe);

            // Jika sedang masa kunci akses 45 detik, langsung minimalkan browser lagi
            if browser && self.lock_gate.is_locked(now) {
                unsafe {
                    let _ = ShowWindow(fg, SW_MINIMIZE);
                }
            }

            let (bar_val, bar_focused) = if browser {
                self.read_browser_bar_throttled(fg)
            } else {
                (None, false)
            };

            if doc.blocker.enabled && browser {
                if let Some((kind, matched)) = detect_violation(
                    &exe,
                    &title,
                    bar_val.as_deref(),
                    bar_focused,
                    &self.cached_blocked_set,
                    &self.cached_keywords,
                ) {
                    let hwnd_key = fg.0 as isize;
                    let mut auto_closed = false;
                    let mut lock_until = None;
                    if matches!(
                        doc.blocker.strict_mode,
                        StrictMode::ForceClose | StrictMode::Lock
                    ) && self.close_gate.can_close(hwnd_key, now)
                    {
                        auto_closed = close_browser_tab_safely(self.uia.as_ref(), fg);
                        self.close_gate.record_close(hwnd_key, now);
                    }
                    if doc.blocker.strict_mode == StrictMode::Lock {
                        let until = self.lock_gate.engage(now, ACCESS_LOCK_DURATION_MS);
                        lock_until = Some(until);
                        unsafe {
                            let _ = ShowWindow(fg, SW_MINIMIZE);
                        }
                    }
                    if self.debouncer.should_emit(kind, &matched, now) {
                        alert = Some(GuardAlert {
                            kind,
                            app: exe.clone(),
                            matched: mask_match(kind, &matched),
                            at: now,
                            auto_closed,
                            lock_until,
                        });
                    }
                }
            }

            if screen_time_enabled && !exe.is_empty() {
                let site = if browser {
                    bar_val
                        .as_deref()
                        .and_then(extract_domain_from_bar)
                        .or_else(|| extract_domain_from_title(&exe, &title))
                } else {
                    None
                };
                let local = Local::now();
                self.screen_time.record_seconds(
                    local.date_naive(),
                    local.time().hour() as usize,
                    &exe,
                    site.as_deref(),
                    idle_ms(),
                    receives_input(),
                    dt_secs,
                );
                if self.last_flush_at.elapsed() >= Duration::from_secs(30) {
                    let _ = self.screen_time.flush();
                    self.last_flush_at = Instant::now();
                }
            }
        }

        let today = Local::now().date_naive();
        GuardWatchUpdate {
            alert,
            screen_time: Some(self.screen_time.today_summary(today)),
            hosts_applied: self.cached_hosts_applied,
            helper_installed: self.cached_helper_installed,
            locked_remaining_secs: self.lock_gate.remaining_ms(now).div_ceil(1000),
        }
    }

    pub fn flush(&mut self) {
        let _ = self.screen_time.flush();
    }

    fn read_browser_bar_throttled(&mut self, hwnd: HWND) -> (Option<String>, bool) {
        let key = hwnd.0 as isize;
        if self.last_uia_at.elapsed() < Duration::from_millis(550) {
            if let Some((cached_hwnd, val, foc)) = &self.cached_bar {
                if *cached_hwnd == key {
                    return (Some(val.clone()), *foc);
                }
            }
            return (None, false);
        }
        self.last_uia_at = Instant::now();
        let Some(uia) = &self.uia else {
            return (None, false);
        };
        if let Some((val, foc)) = read_address_bar_uia(uia, hwnd) {
            self.cached_bar = Some((key, val.clone(), foc));
            (Some(val), foc)
        } else {
            self.cached_bar = None;
            (None, false)
        }
    }
}

pub fn is_helper_installed() -> bool {
    Path::new(HELPER_INSTALL_DIR).join(HELPER_EXE_NAME).is_file()
}

/// Memicu pemasangan hosts guard elevated via biner tunggal (1x prompt UAC via `ShellExecuteW("runas")`).
pub fn trigger_install_guard_helper(config_path: &Path) -> Result<(), String> {
    let cur_exe = std::env::current_exe()
        .map_err(|e| format!("Gagal membaca lokasi biner utama: {e}"))?;
    let params = format!("--guard install --config \"{}\"", config_path.to_string_lossy());
    let file_h = HSTRING::from(cur_exe.as_os_str());
    let params_h = HSTRING::from(params);
    let ret = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(file_h.as_ptr()),
            PCWSTR(params_h.as_ptr()),
            None,
            SW_SHOWNORMAL,
        )
    };
    if (ret.0 as isize) <= 32 {
        return Err("uac_denied".to_string());
    }
    Ok(())
}

/// Menerapkan perubahan daftar blokir ke `hosts` lewat Scheduled Task (tanpa prompt UAC).
pub fn trigger_sync_hosts_via_task() -> bool {
    if !is_helper_installed() {
        return false;
    }
    Command::new("schtasks")
        .args(["/Run", "/TN", SCHEDULED_TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Mengembalikan `(user_idle_secs, last_input_tick_dwtime)` 100% lokal (0 keylogger, 0 hook).
pub fn query_user_input_idle() -> (u32, u32) {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii).as_bool() {
            let now_low = GetTickCount64() & 0xFFFF_FFFF;
            let delta_ms = now_low.wrapping_sub(lii.dwTime as u64) & 0xFFFF_FFFF;
            ((delta_ms / 1_000) as u32, lii.dwTime)
        } else {
            (0, 0)
        }
    }
}

fn idle_ms() -> u64 {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut lii).as_bool() {
            let now_tick = GetTickCount64();
            let last_u32 = lii.dwTime as u64;
            let now_low = now_tick & 0xFFFF_FFFF;
            now_low.wrapping_sub(last_u32) & 0xFFFF_FFFF
        } else {
            0
        }
    }
}

fn receives_input() -> bool {
    unsafe {
        let Ok(desktop) = GetThreadDesktop(GetCurrentThreadId()) else {
            return false;
        };
        let mut active = BOOL::default();
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_IO,
            Some((&raw mut active).cast()),
            std::mem::size_of::<BOOL>() as u32,
            None,
        )
        .is_ok()
            && active.as_bool()
    }
}

fn foreground_exe_name(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
        path.file_name().map(|n| n.to_string_lossy().into_owned())
    }
}

fn foreground_window_title(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize])
        } else {
            String::new()
        }
    }
}

fn read_address_bar_uia(uia: &IUIAutomation, hwnd: HWND) -> Option<(String, bool)> {
    unsafe {
        let root = uia.ElementFromHandle(hwnd).ok()?;
        let walker = uia.ControlViewWalker().ok()?;
        let mut stack = vec![root];
        let mut visited = 0usize;
        while let Some(el) = stack.pop() {
            visited += 1;
            if visited > 140 {
                break;
            }
            let Ok(ty) = el.CurrentControlType() else {
                continue;
            };
            if ty == UIA_DocumentControlTypeId {
                continue;
            }
            if ty == UIA_EditControlTypeId {
                if el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false) {
                    continue;
                }
                let id = el.CurrentAutomationId().unwrap_or_default().to_string().to_lowercase();
                let class = el.CurrentClassName().unwrap_or_default().to_string().to_lowercase();
                let name = el.CurrentName().unwrap_or_default().to_string().to_lowercase();
                if id == "urlbar-input"
                    || id == "addresseditbox"
                    || class.contains("omnibox")
                    || matches!(
                        name.as_str(),
                        "address and search bar"
                            | "search or enter web address"
                            | "bilah alamat dan penelusuran"
                            | "address bar"
                    )
                {
                    let focused = el
                        .CurrentHasKeyboardFocus()
                        .map(|b| b.as_bool())
                        .unwrap_or(false);
                    let value: IUIAutomationValuePattern =
                        el.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
                    let text = value.CurrentValue().ok()?.to_string();
                    return Some((text, focused));
                }
                continue;
            }
            let mut child = walker.GetFirstChildElement(&el);
            let mut children = Vec::new();
            while let Ok(elem) = child {
                if children.len() + stack.len() + visited >= 140 {
                    break;
                }
                child = walker.GetNextSiblingElement(&elem);
                children.push(elem);
            }
            stack.extend(children.into_iter().rev());
        }
    }
    None
}

fn try_close_tab_uia(uia: &IUIAutomation, hwnd: HWND) -> bool {
    unsafe {
        let Ok(root) = uia.ElementFromHandle(hwnd) else {
            return false;
        };
        let Ok(walker) = uia.ControlViewWalker() else {
            return false;
        };
        let mut stack = vec![root];
        let mut visited = 0usize;
        while let Some(el) = stack.pop() {
            visited += 1;
            if visited > 220 {
                break;
            }
            let Ok(ty) = el.CurrentControlType() else {
                continue;
            };
            if ty == UIA_DocumentControlTypeId {
                continue;
            }
            if ty == UIA_TabItemControlTypeId {
                let selected = el
                    .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                    .ok()
                    .and_then(|p| p.CurrentIsSelected().ok())
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
                if selected {
                    let mut tab_stack = vec![el];
                    let mut sub = 0usize;
                    while let Some(node) = tab_stack.pop() {
                        sub += 1;
                        if sub > 16 {
                            break;
                        }
                        if node.CurrentControlType().ok() == Some(UIA_ButtonControlTypeId) {
                            let name = node.CurrentName().unwrap_or_default().to_string().to_lowercase();
                            let id = node.CurrentAutomationId().unwrap_or_default().to_string().to_lowercase();
                            if id.contains("close")
                                || name == "close"
                                || name == "tutup"
                                || name.contains("close tab")
                                || name.contains("tutup tab")
                            {
                                if let Ok(inv) =
                                    node.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                                {
                                    if inv.Invoke().is_ok() {
                                        return true;
                                    }
                                }
                            }
                        }
                        let mut c = walker.GetFirstChildElement(&node);
                        while let Ok(kid) = c {
                            c = walker.GetNextSiblingElement(&kid);
                            tab_stack.push(kid);
                        }
                    }
                    return false;
                }
                continue;
            }
            let mut child = walker.GetFirstChildElement(&el);
            let mut kids = Vec::new();
            while let Ok(k) = child {
                if kids.len() + stack.len() + visited >= 220 {
                    break;
                }
                child = walker.GetNextSiblingElement(&k);
                kids.push(k);
            }
            stack.extend(kids.into_iter().rev());
        }
    }
    false
}

fn send_safe_ctrl_w() -> bool {
    unsafe {
        // Lepas semua modifier (terutama Shift!) agar MUSTAHIL terkirim Ctrl+Shift+W (tutup seluruh jendela)
        let mut seq: Vec<INPUT> = Vec::with_capacity(12);
        for vk in [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_MENU, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN] {
            if (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 {
                seq.push(key_input(vk, true));
            }
        }
        seq.push(key_input(VK_CONTROL, false));
        seq.push(key_input(VIRTUAL_KEY(0x57), false)); // 'W'
        seq.push(key_input(VIRTUAL_KEY(0x57), true));
        seq.push(key_input(VK_CONTROL, true));
        SendInput(&seq, std::mem::size_of::<INPUT>() as i32) > 0
    }
}

fn key_input(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn close_browser_tab_safely(uia: Option<&IUIAutomation>, fg: HWND) -> bool {
    if let Some(u) = uia {
        if try_close_tab_uia(u, fg) {
            return true;
        }
    }
    if unsafe { GetForegroundWindow() } == fg {
        return send_safe_ctrl_w();
    }
    false
}
