// [Diubah oleh Gemini - 2026-12-13] Fix Bug Notif Windows (sinkron + WM_ENDSESSION + Kernel Watchdog) & Fix Gagal Buka Notch (aktivasi relaunch + klik kiri Tray)

use crate::hotkeys::{
    HotkeyGuard, HK_EMERGENCY_RECOVER, HK_HIDE_TO_LINE, HK_PALETTE, HK_SETTINGS,
};
use crate::pro_windows::{register_pro_classes, ProWindows};
use crate::recovery::restore_user_environment_now;
use crate::tray::{
    TrayIcon, TRAY_CMD_HIDE_LINE, TRAY_CMD_QUIT, TRAY_CMD_SETTINGS, TRAY_CMD_TOGGLE, WM_APP_TRAY,
};
use chrono::Local;
use lumen_core::calendar_id::{default_ics_path, parse_ics_events, ClipboardItem, FileShelf};
use lumen_core::companion::CompanionChime;
use lumen_core::dock::DesktopWidgetKind;
use lumen_core::finance::FinanceLedger;
use lumen_core::guard::{now_ms, GuardDoc};
use lumen_core::layout::{solve_idle_geometry, RectF};
use lumen_core::navigation::{
    parse_quick_finance_input, InlineInputMode, LyricsLoadStatus, SettingsInlineFocus, ShellState,
    UiAction,
};
use lumen_core::notes::NotesVault;
use lumen_core::prayer::{DEFAULT_LAT_DEG, DEFAULT_LON_DEG};
use lumen_core::prompter::PrompterState;
use lumen_core::qr::encode_qr;
use lumen_core::settings::{NotchPage, Settings, ThemeMode, TonePreset};
use lumen_core::theme::ThemePalette;
use lumen_core::wellness::WellnessState;
use lumen_render::canvas::Canvas;
use lumen_render::device::GraphicsDevice;
use lumen_render::scenes::palette_ui::render_palette_window;
use lumen_render::scenes::settings_ui::render_settings_window;
use lumen_render::scenes::{render_notch_frame, NotchHitArea};
use lumen_render::surface::LiveSurface;
use lumen_render::vsync::{VsyncPacer, WM_APP_VSYNC_TICK};
use lumen_render::widgets::HitMap;
use lumen_sensors::banner_win::restore_default_banners_now;
use lumen_sensors::clipboard_win::{read_clipboard_text_now, ClipboardContent};
use lumen_sensors::desktop_pro_win::{
    activate_dock_item, close_hwnd, is_start_with_windows_enabled, launch_path, lock_workstation,
    minimize_hwnd, open_camera_mirror, open_downloads_folder, open_ms_settings, open_recycle_bin,
    restart_pc, set_start_with_windows, sleep_pc, trigger_voice_dictation,
};
use lumen_sensors::guard_win::query_user_input_idle;
use lumen_sensors::hub::SensorHub;
use lumen_sensors::snip_ocr_win::capture_primary_screen_bgra;
use lumen_sensors::{
    LyricsFetchResult, MediaCommand, SensorCommand, SensorSnapshot, WM_APP_SENSOR_UPDATE,
};
use std::cell::RefCell;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{implement, w, BOOL, HRESULT, PCWSTR, Ref, Result};
use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HGLOBAL, HMODULE, HWND,
    LPARAM, LRESULT, POINT, POINTL, RECT, S_OK, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MonitorFromPoint,
    MonitorFromWindow, SetWindowRgn, HGDIOBJ, HMONITOR, HRGN, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, RGN_OR,
};
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, OleInitialize,
    OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, DROPEFFECT,
    DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForMonitor, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
    VK_RETURN, VK_UP, VK_V,
};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEMOUSE,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, DragAcceptFiles, DragFinish, DragQueryFileW, ILCreateFromPathW, ILFree,
    SHCreateShellItemArrayFromIDLists, HDROP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetClientRect, GetCursorPos, GetMessageW, GetWindowRect, KillTimer, LoadCursorW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW, IDC_HAND, MSG, MSGFLT_ALLOW,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_DROPFILES,
    WM_ENDSESSION, WM_ERASEBKGND, WM_HOTKEY, WM_INPUT, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCACTIVATE, WM_NCHITTEST,
    WM_NCPAINT, WM_PAINT, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSW,
    WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_POPUP, WS_SYSMENU,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const MAIN_CANVAS_W_DIP: f32 = 840.0;
const MAIN_CANVAS_H_DIP: f32 = 310.0;
const SETTINGS_W_DIP: f32 = 800.0;
const SETTINGS_H_DIP: f32 = 540.0;
const PALETTE_W_DIP: f32 = 520.0;
const PALETTE_H_DIP: f32 = 320.0;

const TIMER_CLOCK_ID: usize = 1;
const TIMER_DRAG_TICK_ID: usize = 2;
const TIMER_HOVER_EXPAND_ID: usize = 3;
const TIMER_HOVER_CLOSE_ID: usize = 4;
const TIMER_OUTSIDE_CLICK_ID: usize = 5;
const TIMER_LIVING_IDLE_ID: usize = 6;

const HOVER_CLOSE_GRACE_MS: u32 = 260;
const OUTSIDE_CLICK_POLL_MS: u32 = 120;
const LIVING_IDLE_TICK_MS: u32 = 55;
const LIVING_IDLE_DORMANT_MS: u32 = 160;
const BLOOM_BEAT_TICK_MS: u32 = 33;
const BLOOM_SILENT_POLL_MS: u32 = 150;
const LYRICS_CLOCK_TICK_MS: u32 = 140;
const CF_UNICODETEXT_FORMAT: u16 = 13;
const CF_HDROP_FORMAT: u16 = 15;
const WM_COPYDATA_MSG: u32 = 0x004A;
const WM_COPYGLOBALDATA_MSG: u32 = 0x0049;
const SHELF_DRAG_THRESHOLD_DIP: f32 = 6.0;
const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
const HID_USAGE_GENERIC_MOUSE: u16 = 0x02;
const RI_MOUSE_WHEEL_FLAG: u16 = 0x0400;

const CLASS_MAIN: PCWSTR = w!("LumenV3Main");
const CLASS_SETTINGS: PCWSTR = w!("LumenV3Settings");
const CLASS_PALETTE: PCWSTR = w!("LumenV3Palette");
const ACTIVATE_EXISTING_MSG_NAME: PCWSTR = w!("Lumen.V3.ActivateExisting");

/// Mengirim sinyal ke instance Lumen Notch yang sudah berjalan di desktop aktif agar
/// langsung bangun dari mode sembunyi/idle dan memekarkan panel Notch di layar pengguna.
pub fn activate_existing_instance(open_settings: bool) -> bool {
    let msg = unsafe { RegisterWindowMessageW(ACTIVATE_EXISTING_MSG_NAME) };
    if msg == 0 {
        return false;
    }
    let Ok(existing) = (unsafe { FindWindowW(CLASS_MAIN, PCWSTR::null()) }) else {
        return false;
    };
    if existing.0.is_null() {
        return false;
    }
    unsafe {
        PostMessageW(
            Some(existing),
            msg,
            WPARAM(usize::from(open_settings)),
            LPARAM(0),
        )
        .is_ok()
    }
}

/// Memulihkan visibilitas & membuka panel Notch ketika pengguna mengklik shortcut aplikasi saat sudah berjalan.
/// Mengembalikan `true` jika `settings.json` berubah (mis. keluar dari `hidden_to_line`).
fn apply_relaunch_activation(state: &mut ShellState) -> bool {
    let mut settings_dirty = false;
    if state.settings.hidden_to_line {
        state.settings.hidden_to_line = false;
        settings_dirty = true;
    }
    state.wake_from_idle_bloom();
    state.drag.reset_home();
    state.set_expanded(true);
    settings_dirty
}

const SETTINGS_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const SETTINGS_EX_STYLE: WINDOW_EX_STYLE = WS_EX_NOREDIRECTIONBITMAP;

#[derive(Debug, Clone, Copy, PartialEq)]
struct MainWindowGeometry {
    dpi: f32,
    work_area_dip: RectF,
    home_win_x_dip: f32,
    home_win_y_dip: f32,
    win_x_px: i32,
    win_y_px: i32,
    win_w_px: i32,
    win_h_px: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SettingsWindowRect {
    outer_x_px: i32,
    outer_y_px: i32,
    outer_w_px: i32,
    outer_h_px: i32,
    client_w_px: u32,
    client_h_px: u32,
}

fn compute_main_window_geometry(work_px: RECT, dpi: f32) -> MainWindowGeometry {
    let dpi = dpi.max(96.0);
    let scale = dpi / 96.0;
    let work_area_dip = RectF::new(
        (work_px.left as f32) / scale,
        (work_px.top as f32) / scale,
        ((work_px.right - work_px.left) as f32) / scale,
        ((work_px.bottom - work_px.top) as f32) / scale,
    );
    let home_win_x_dip = work_area_dip.x + (work_area_dip.w - MAIN_CANVAS_W_DIP) * 0.5;
    let home_win_y_dip = work_area_dip.y;
    let win_w_px = (MAIN_CANVAS_W_DIP * scale).round() as i32;
    let win_h_px = (MAIN_CANVAS_H_DIP * scale).round() as i32;
    let win_x_px = (home_win_x_dip * scale).round() as i32;
    let win_y_px = (home_win_y_dip * scale).round() as i32;
    MainWindowGeometry {
        dpi,
        work_area_dip,
        home_win_x_dip,
        home_win_y_dip,
        win_x_px,
        win_y_px,
        win_w_px,
        win_h_px,
    }
}

fn compute_settings_window_rect(work_area_dip: RectF, dpi: f32) -> SettingsWindowRect {
    let dpi = dpi.max(96.0);
    let scale = dpi / 96.0;
    let client_w_px = (SETTINGS_W_DIP * scale).round().max(1.0) as i32;
    let client_h_px = (SETTINGS_H_DIP * scale).round().max(1.0) as i32;
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: client_w_px,
        bottom: client_h_px,
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(
            &mut rc,
            SETTINGS_STYLE,
            false,
            SETTINGS_EX_STYLE,
            dpi.round() as u32,
        );
    }
    let outer_w_px = (rc.right - rc.left).max(client_w_px);
    let outer_h_px = (rc.bottom - rc.top).max(client_h_px);
    let work_cx_px = (work_area_dip.center_x() * scale).round() as i32;
    let work_cy_px = (work_area_dip.center_y() * scale).round() as i32;
    let work_left_px = (work_area_dip.x * scale).round() as i32;
    let work_top_px = (work_area_dip.y * scale).round() as i32;
    let outer_x_px = (work_cx_px - outer_w_px / 2).max(work_left_px);
    let outer_y_px = (work_cy_px - outer_h_px / 2).max(work_top_px);
    SettingsWindowRect {
        outer_x_px,
        outer_y_px,
        outer_w_px,
        outer_h_px,
        client_w_px: client_w_px as u32,
        client_h_px: client_h_px as u32,
    }
}

#[derive(Debug, Clone, Copy)]
struct ShelfDragCandidate {
    idx: usize,
    start_x: f32,
    start_y: f32,
}

struct AppRuntime {
    hinstance: HMODULE,
    dev: GraphicsDevice,
    state: ShellState,
    config_path: PathBuf,
    wellness_path: PathBuf,
    shelf_path: PathBuf,
    guard_path: PathBuf,
    notes_path: PathBuf,
    finance_path: PathBuf,
    prompter_path: PathBuf,
    work_area_dip: RectF,
    dpi: f32,
    home_win_x_dip: f32,
    home_win_y_dip: f32,
    main_hwnd: HWND,
    main_surface: LiveSurface,
    main_hits: HitMap,
    last_hit_area: Option<NotchHitArea>,
    applied_rgn_key: Option<Vec<[i32; 5]>>,
    vsync: Option<VsyncPacer>,
    sensors: SensorHub,
    pro_wins: ProWindows,
    last_lyrics_req: String,
    lyrics_retry_after: Option<Instant>,
    lyrics_retry_count: u8,
    settings_hwnd: Option<HWND>,
    settings_surface: Option<LiveSurface>,
    settings_hits: HitMap,
    palette_hwnd: Option<HWND>,
    palette_surface: Option<LiveSurface>,
    palette_hits: HitMap,
    tracking_mouse: bool,
    pending_shelf_drag: Option<ShelfDragCandidate>,
    dragging_shelf_out: bool,
    hover_expand_armed: bool,
    hover_close_armed: bool,
    outside_click_armed: bool,
    living_idle_armed: bool,
    living_timer_ms: u32,
    anim_timer_active: bool,
    bloom_wake_grace_ticks: u8,
    relaunch_open_grace_ticks: u8,
    outside_hover_ticks: u8,
    last_caps_lock: bool,
    last_input_tick_dw: u32,
    wallpaper_rotate_secs: u32,
    msg_taskbar_created: u32,
    msg_activate_existing: u32,
    last_tick: Instant,
    last_living_tick: Instant,
    last_trim_at: Instant,
    last_gaze_cursor_px: (i32, i32),
    last_win_pos_px: Option<(i32, i32)>,
    _tray: TrayIcon,
    _hotkeys: HotkeyGuard,
}

thread_local! {
    static APP: RefCell<Option<AppRuntime>> = const { RefCell::new(None) };
}

struct OleGuard(bool);

impl OleGuard {
    fn init() -> Self {
        let ok = unsafe { OleInitialize(None).is_ok() };
        Self(ok)
    }
}

impl Drop for OleGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                OleUninitialize();
            }
        }
    }
}

fn should_arm_ole_drop_tray(expanded: bool, can_expand_menu: bool, has_file_hdrop: bool) -> bool {
    !expanded && can_expand_menu && has_file_hdrop
}

fn should_start_shelf_drag_out(start_x: f32, start_y: f32, cur_x: f32, cur_y: f32) -> bool {
    (cur_x - start_x).hypot(cur_y - start_y) >= SHELF_DRAG_THRESHOLD_DIP
}

#[implement(IDropSource)]
struct NotchDropSource;

impl IDropSource_Impl for NotchDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        fescapepressed: BOOL,
        grfkeystate: MODIFIERKEYS_FLAGS,
    ) -> HRESULT {
        if fescapepressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grfkeystate.0 & MK_LBUTTON.0) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Membentuk `IDataObject` Shell Windows asli dari 1 atau banyak berkas lokal agar bisa di-Drag-Out ke Explorer, WhatsApp, Discord, Browser, dll.
fn create_shell_file_data_object(paths: &[PathBuf]) -> std::result::Result<IDataObject, String> {
    let existing: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
    if existing.is_empty() {
        return Err("Berkas tidak ditemukan di disk".to_string());
    }

    let mut pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(existing.len());
    for p in &existing {
        let mut wide: Vec<u16> = p.as_os_str().to_string_lossy().encode_utf16().collect();
        wide.push(0);
        let pidl = unsafe { ILCreateFromPathW(PCWSTR(wide.as_ptr())) };
        if pidl.is_null() {
            for prev in pidls {
                unsafe { ILFree(Some(prev.cast_const())) };
            }
            return Err(format!("Gagal membaca path Shell: {}", p.display()));
        }
        pidls.push(pidl);
    }

    let const_pidls: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| p.cast_const()).collect();
    let res = unsafe {
        SHCreateShellItemArrayFromIDLists(&const_pidls)
            .and_then(|arr| arr.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
    };
    for pidl in pidls {
        unsafe { ILFree(Some(pidl.cast_const())) };
    }
    res.map_err(|e| format!("Gagal membuat objek drag berkas: {e}"))
}

/// Memulai operasi OLE Drag-Out native (wajib dipanggil di luar borrow `APP` karena `DoDragDrop` menjalankan nested message loop).
fn start_ole_file_drag_out(paths: &[PathBuf]) -> std::result::Result<DROPEFFECT, String> {
    let data_obj = create_shell_file_data_object(paths)?;
    let drop_source: IDropSource = NotchDropSource.into();
    let mut effect = DROPEFFECT_NONE;
    let hr = unsafe {
        DoDragDrop(
            &data_obj,
            &drop_source,
            DROPEFFECT_COPY | DROPEFFECT_LINK,
            &mut effect,
        )
    };
    if hr == DRAGDROP_S_DROP {
        Ok(effect)
    } else {
        Ok(DROPEFFECT_NONE)
    }
}

/// Membaca delta scroll roda mouse dari `WM_INPUT` (Mouse-only, 0 keyboard hook, 0 heap alloc).
fn read_raw_mouse_wheel_delta(hraw: HRAWINPUT) -> Option<i16> {
    let mut raw = RAWINPUT::default();
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let copied = unsafe {
        GetRawInputData(
            hraw,
            RID_INPUT,
            Some(&mut raw as *mut RAWINPUT as *mut core::ffi::c_void),
            &mut size,
            std::mem::size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if copied == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE.0 {
        return None;
    }
    let mouse = unsafe { raw.data.mouse };
    let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
    if (flags & RI_MOUSE_WHEEL_FLAG) == 0 {
        return None;
    }
    let delta = unsafe { mouse.Anonymous.Anonymous.usButtonData } as i16;
    (delta != 0).then_some(delta)
}

fn data_object_has_hdrop(data_obj: &IDataObject) -> bool {
    let fmt = FORMATETC {
        cfFormat: CF_HDROP_FORMAT,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    unsafe { data_obj.QueryGetData(&fmt).is_ok() }
}

fn data_object_has_text(data_obj: &IDataObject) -> bool {
    let fmt = FORMATETC {
        cfFormat: CF_UNICODETEXT_FORMAT,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    unsafe { data_obj.QueryGetData(&fmt).is_ok() }
}

fn extract_text_from_data_object(data_obj: &IDataObject) -> Option<String> {
    let fmt = FORMATETC {
        cfFormat: CF_UNICODETEXT_FORMAT,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let Ok(mut medium) = (unsafe { data_obj.GetData(&fmt) }) else {
        return None;
    };
    let text = if medium.tymed == (TYMED_HGLOBAL.0 as u32) {
        let hglobal = unsafe { medium.u.hGlobal };
        if !hglobal.is_invalid() {
            unsafe {
                let ptr = GlobalLock(HGLOBAL(hglobal.0)) as *const u16;
                if ptr.is_null() {
                    None
                } else {
                    let mut len = 0usize;
                    while len < 8_192 && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let s = String::from_utf16_lossy(slice);
                    let _ = GlobalUnlock(HGLOBAL(hglobal.0));
                    let trimmed = s.trim();
                    (!trimmed.is_empty()).then(|| trimmed.to_string())
                }
            }
        } else {
            None
        }
    } else {
        None
    };
    unsafe {
        ReleaseStgMedium(&mut medium);
    }
    text
}

fn extract_paths_from_hdrop(hdrop: HDROP) -> Vec<PathBuf> {
    let mut dropped = Vec::new();
    unsafe {
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None);
            if len > 0 {
                let mut buf = vec![0u16; (len as usize) + 1];
                let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                if copied > 0 {
                    let path_str = String::from_utf16_lossy(&buf[..copied as usize]);
                    dropped.push(PathBuf::from(path_str));
                }
            }
        }
    }
    dropped
}

fn extract_paths_from_data_object(data_obj: &IDataObject) -> Vec<PathBuf> {
    let fmt = FORMATETC {
        cfFormat: CF_HDROP_FORMAT,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let Ok(mut medium) = (unsafe { data_obj.GetData(&fmt) }) else {
        return Vec::new();
    };
    let paths = if medium.tymed == (TYMED_HGLOBAL.0 as u32) {
        let hglobal = unsafe { medium.u.hGlobal };
        if !hglobal.is_invalid() {
            extract_paths_from_hdrop(HDROP(hglobal.0))
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    unsafe {
        ReleaseStgMedium(&mut medium);
    }
    paths
}

#[implement(IDropTarget)]
struct NotchDropTarget;

impl IDropTarget_Impl for NotchDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let has_files = pdataobj.as_ref().is_some_and(data_object_has_hdrop);
        let has_text = !has_files && pdataobj.as_ref().is_some_and(data_object_has_text);
        let accepted = with_app(|app| {
            if app.dragging_shelf_out {
                return false;
            }
            if app.state.expanded {
                if has_files {
                    app.state.drop_tray_armed = true;
                    app.state.active_page = NotchPage::Files;
                    app.state.files_sub_tab = 0;
                    app.render_main();
                    return true;
                }
                if has_text {
                    app.state.drop_tray_armed = true;
                    app.state.active_page = NotchPage::Files;
                    app.state.files_sub_tab = 0;
                    app.state.files_right_tab = 0;
                    app.render_main();
                    return true;
                }
                return false;
            }
            if should_arm_ole_drop_tray(
                app.state.expanded,
                app.state.drag.can_expand_menu(),
                has_files,
            ) && app.state.on_external_file_drag_approach()
            {
                app.state.expand_spring.snap(1.0);
                app.outside_hover_ticks = 0;
                app.sensors.set_expanded(true);
                app.sync_expanded_watchers();
                app.sync_window_position();
                app.render_main();
                return true;
            }
            false
        })
        .unwrap_or(false);
        if !pdweffect.is_null() {
            unsafe {
                *pdweffect = if accepted {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let armed = with_app(|app| app.state.drop_tray_armed).unwrap_or(false);
        if !pdweffect.is_null() {
            unsafe {
                *pdweffect = if armed {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        with_app(|app| {
            if app.state.on_external_file_drag_leave() {
                app.sensors.set_expanded(app.state.expanded);
                app.sync_expanded_watchers();
                app.sync_window_position();
                app.wake_animation();
                app.render_main();
            }
        });
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let paths = pdataobj
            .as_ref()
            .map(extract_paths_from_data_object)
            .unwrap_or_default();
        let accepted = if !paths.is_empty() {
            with_app(|app| {
                app.handle_dropped_files(&paths);
            });
            true
        } else if let Some(txt) = pdataobj.as_ref().and_then(extract_text_from_data_object) {
            with_app(|app| {
                app.handle_dropped_text(txt);
            });
            true
        } else {
            with_app(|app| {
                app.state.drop_tray_armed = false;
                app.render_main();
            });
            false
        };
        if !pdweffect.is_null() {
            unsafe {
                *pdweffect = if accepted {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
        Ok(())
    }
}

pub fn run_app(open_settings_on_start: bool) -> Result<()> {
    let _ole_guard = OleGuard::init();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let hinstance = unsafe { GetModuleHandleW(None)? };
    register_classes(hinstance)?;
    register_pro_classes(
        hinstance,
        dock_wnd_proc,
        pro_aux_wnd_proc,
        launchpad_wnd_proc,
        snip_wnd_proc,
        colorpick_wnd_proc,
    );

    let now = Local::now();
    let config_path = Settings::default_config_path();
    let wellness_path = WellnessState::default_path();
    let shelf_path = FileShelf::default_path();
    let guard_path = GuardDoc::default_path();
    let notes_path = NotesVault::default_path();
    let finance_path = FinanceLedger::default_path();
    let prompter_path = PrompterState::default_path();
    let mut settings = Settings::load_or_default(&config_path);
    settings.start_with_windows = is_start_with_windows_enabled();
    let wellness = WellnessState::load_or_default(&wellness_path, now.date_naive());
    let shelf = FileShelf::load_or_default(&shelf_path);
    let state = ShellState::new_live(settings, wellness, shelf, now);

    let dev = GraphicsDevice::new_live()?;
    let (work_px, initial_dpi) = primary_work_area_and_dpi();
    let mut geom = compute_main_window_geometry(work_px, initial_dpi);

    let main_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS_MAIN,
            w!("Lumen Notch"),
            WS_POPUP,
            geom.win_x_px,
            geom.win_y_px,
            geom.win_w_px,
            geom.win_h_px,
            None,
            None,
            Some(hinstance.into()),
            None,
        )?
    };

    let actual_dpi = unsafe { GetDpiForWindow(main_hwnd) as f32 }.max(96.0);
    if (actual_dpi - geom.dpi).abs() > 0.5 {
        let mon = unsafe { MonitorFromWindow(main_hwnd, MONITOR_DEFAULTTONEAREST) };
        let (actual_work_px, _) = monitor_work_area_and_dpi(mon);
        geom = compute_main_window_geometry(actual_work_px, actual_dpi);
        unsafe {
            let _ = SetWindowPos(
                main_hwnd,
                None,
                geom.win_x_px,
                geom.win_y_px,
                geom.win_w_px,
                geom.win_h_px,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
    let main_surface = LiveSurface::new(
        &dev,
        main_hwnd,
        geom.win_w_px as u32,
        geom.win_h_px as u32,
        geom.dpi,
    )?;
    let ole_drop_registered = unsafe {
        let policy = DWMNCRP_DISABLED.0 as u32;
        let _ = DwmSetWindowAttribute(
            main_hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&policy as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        // Izinkan pesan drag-drop lintas level integritas UIPI
        let _ = ChangeWindowMessageFilterEx(main_hwnd, WM_DROPFILES, MSGFLT_ALLOW, None);
        let _ = ChangeWindowMessageFilterEx(main_hwnd, WM_COPYDATA_MSG, MSGFLT_ALLOW, None);
        let _ = ChangeWindowMessageFilterEx(main_hwnd, WM_COPYGLOBALDATA_MSG, MSGFLT_ALLOW, None);
        let drop_target: IDropTarget = NotchDropTarget.into();
        if RegisterDragDrop(main_hwnd, &drop_target).is_ok() {
            true
        } else {
            DragAcceptFiles(main_hwnd, true);
            false
        }
    };
    let _ = ole_drop_registered;
    let vsync = VsyncPacer::start(main_hwnd).ok();
    let sensors = SensorHub::start(main_hwnd);
    let tray = TrayIcon::add(main_hwnd);
    let hotkeys = HotkeyGuard::register_defaults(main_hwnd);
    let msg_taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let msg_activate_existing = unsafe { RegisterWindowMessageW(ACTIVATE_EXISTING_MSG_NAME) };
    if msg_activate_existing != 0 {
        unsafe {
            let _ = ChangeWindowMessageFilterEx(main_hwnd, msg_activate_existing, MSGFLT_ALLOW, None);
        }
    }
    let initial_caps = unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 };

    let runtime = AppRuntime {
        hinstance,
        dev,
        state,
        config_path,
        wellness_path,
        shelf_path,
        guard_path,
        notes_path,
        finance_path,
        prompter_path,
        work_area_dip: geom.work_area_dip,
        dpi: geom.dpi,
        home_win_x_dip: geom.home_win_x_dip,
        home_win_y_dip: geom.home_win_y_dip,
        main_hwnd,
        main_surface,
        main_hits: HitMap::default(),
        last_hit_area: None,
        applied_rgn_key: None,
        vsync,
        sensors,
        pro_wins: ProWindows::default(),
        last_lyrics_req: String::new(),
        lyrics_retry_after: None,
        lyrics_retry_count: 0,
        settings_hwnd: None,
        settings_surface: None,
        settings_hits: HitMap::default(),
        palette_hwnd: None,
        palette_surface: None,
        palette_hits: HitMap::default(),
        tracking_mouse: false,
        pending_shelf_drag: None,
        dragging_shelf_out: false,
        hover_expand_armed: false,
        hover_close_armed: false,
        outside_click_armed: false,
        living_idle_armed: false,
        living_timer_ms: 0,
        anim_timer_active: false,
        bloom_wake_grace_ticks: 0,
        relaunch_open_grace_ticks: 0,
        outside_hover_ticks: 0,
        last_caps_lock: initial_caps,
        last_input_tick_dw: query_user_input_idle().1,
        wallpaper_rotate_secs: 0,
        msg_taskbar_created,
        msg_activate_existing,
        last_tick: Instant::now(),
        last_living_tick: Instant::now(),
        last_trim_at: Instant::now(),
        last_gaze_cursor_px: (i32::MIN, i32::MIN),
        last_win_pos_px: None,
        _tray: tray,
        _hotkeys: hotkeys,
    };

    APP.with(|cell| {
        *cell.borrow_mut() = Some(runtime);
    });

    unsafe {
        let _ = ShowWindow(main_hwnd, SW_SHOWNOACTIVATE);
        let _ = SetTimer(Some(main_hwnd), TIMER_CLOCK_ID, 1_000, None);
        // Raw Input khusus Mouse-only (RIDEV_INPUTSINK) untuk mendeteksi roda scroll saat idle
        // tanpa menyentuh keyboard sama sekali (0 keylogger, 0 global hook).
        let raw_mouse = RAWINPUTDEVICE {
            usUsagePage: HID_USAGE_PAGE_GENERIC,
            usUsage: HID_USAGE_GENERIC_MOUSE,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: main_hwnd,
        };
        let _ = RegisterRawInputDevices(
            &[raw_mouse],
            std::mem::size_of::<RAWINPUTDEVICE>() as u32,
        );
    }

    with_app(|app| {
        app.sensors.send(SensorCommand::UpdateGuardConfig {
            doc: Box::new(app.state.guard.clone()),
            screen_time_enabled: app.state.settings.guard_screen_time_enabled,
        });
        if app.state.settings.hide_windows_banners {
            app.sensors.send(SensorCommand::SetHideWindowsBanners(true));
        }
        if app.state.settings.dock_enabled && app.state.settings.dock_hide_taskbar {
            app.sensors.send(SensorCommand::SetTaskbarHidden(true));
        }
        if app.state.settings.dock_enabled {
            app.sensors.send(SensorCommand::RefreshDockItems(
                app.state.settings.dock_pinned.clone(),
            ));
        }
        if app.state.settings.topbar_enabled {
            app.sensors.send(SensorCommand::SetTopBarPolling(true));
        }
        if app.state.settings.weather_live_enabled {
            app.sensors.send(SensorCommand::RefreshWeather {
                lat: DEFAULT_LAT_DEG,
                lon: DEFAULT_LON_DEG,
            });
        }
        app.render_main();
        app.sync_pro_windows();
        if app.state.companion.is_speaking() || app.state.intro_hello.active {
            app.wake_animation();
        } else {
            app.sync_living_idle_timer();
        }
        if open_settings_on_start {
            app.open_settings_window();
        } else if !app.state.companion.is_speaking() && !app.state.intro_hello.active {
            app.trim_idle_memory();
        }
    });

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Pastikan banner notifikasi Windows selalu pulih secara sinkron sebelum proses benar-benar berakhir
    let _ = restore_default_banners_now();
    APP.with(|cell| {
        *cell.borrow_mut() = None;
    });
    let _ = restore_default_banners_now();
    Ok(())
}

impl AppRuntime {
    fn activate_from_relaunch(&mut self, open_settings: bool) {
        if apply_relaunch_activation(&mut self.state) {
            let _ = self.state.settings.save_atomic(&self.config_path);
        }
        let _ = self.state.tick(10);
        self.outside_hover_ticks = 0;
        self.relaunch_open_grace_ticks = 42; // ~5 detik jeda agar kursor sempat berpindah dari Desktop/Tray ke panel Notch
        self.last_win_pos_px = None;
        unsafe {
            let _ = ShowWindow(self.main_hwnd, SW_SHOWNOACTIVATE);
        }
        self.sync_window_position();
        self.sensors.set_expanded(self.state.expanded);
        self.sync_expanded_watchers();
        self.wake_animation();
        self.render_main();
        if open_settings {
            self.open_settings_window();
        }
    }

    fn scale(&self) -> f32 {
        self.dpi / 96.0
    }

    fn handle_dropped_files(&mut self, dropped: &[PathBuf]) {
        if dropped.is_empty() {
            return;
        }
        let added = self.state.shelf.push_paths(dropped);
        let _ = self.state.shelf.save_atomic(&self.shelf_path);
        self.state.shelf_page = 0;
        self.state.drop_tray_armed = false;
        self.state.active_page = NotchPage::Files;
        self.state.files_sub_tab = 0;
        self.state.status_toast = Some(format!(
            "{added} berkas dititipkan ke Rak File"
        ));
        self.state.on_files_dropped_feedback();
        self.state.set_expanded(true);
        self.sensors.set_expanded(true);
        self.sync_expanded_watchers();
        self.sync_window_position();
        self.wake_animation();
        self.render_main();
    }

    fn handle_dropped_text(&mut self, text: String) {
        self.state.drop_tray_armed = false;
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            self.render_main();
            return;
        }
        self.state.clipboard.push_text(trimmed.clone());
        self.state.clipboard_page = 0;
        self.sensors.send(SensorCommand::CopyClipboard(trimmed));
        self.state.active_page = NotchPage::Files;
        self.state.files_sub_tab = 0;
        self.state.files_right_tab = 0;
        self.state.status_toast = Some("Teks disimpan ke Riwayat Copy & Clipboard".to_string());
        self.state.on_files_dropped_feedback();
        self.state.set_expanded(true);
        self.sensors.set_expanded(true);
        self.sync_expanded_watchers();
        self.sync_window_position();
        self.wake_animation();
        self.render_main();
    }

    fn render_main(&mut self) {
        self.main_surface.begin_draw(&self.dev);
        // Dalam jendela kompak, offset Drag-Aside diterapkan pada posisi jendela (SetWindowPos),
        // sehingga gambar selalu berpusat rapi di dalam kanvas 840x310 tanpa terpotong.
        let saved_offset = self.state.drag.offset;
        self.state.drag.offset.snap(0.0, 0.0);
        let area = render_notch_frame(
            &self.dev,
            MAIN_CANVAS_W_DIP,
            &self.state,
            &mut self.main_hits,
        );
        self.state.drag.offset = saved_offset;
        let dirty_px = hit_area_dirty_rect_px(&area, self.scale());
        let _ = self
            .main_surface
            .end_draw_and_present_dirty(&self.dev, dirty_px);
        self.sync_main_window_region(&area);
        self.last_hit_area = Some(area);
    }

    fn sync_main_window_region(&mut self, area: &NotchHitArea) {
        let scale = self.scale();
        let max_w = (MAIN_CANVAS_W_DIP * scale).round() as i32;
        let max_h = (MAIN_CANVAS_H_DIP * scale).round() as i32;
        let key = compute_hit_region_key(area, scale, max_w, max_h);
        if self.applied_rgn_key.as_ref() != Some(&key) {
            apply_hit_region_key(self.main_hwnd, &key);
            self.applied_rgn_key = Some(key);
        }
    }

    fn sync_window_position(&mut self) {
        let (ox, oy) = self.state.drag.offset_xy();
        // Hindari tumpang tindih dengan macOS Top Menu Bar (26 DIP) saat panel Notch terbuka!
        let topbar_clear = if self.state.settings.topbar_enabled && self.state.expanded {
            28.0
        } else {
            0.0
        };
        let scale = self.scale();
        let x_px = ((self.home_win_x_dip + ox) * scale).round() as i32;
        let y_px = ((self.home_win_y_dip + oy + topbar_clear) * scale).round() as i32;
        if self.last_win_pos_px == Some((x_px, y_px)) {
            return;
        }
        self.last_win_pos_px = Some((x_px, y_px));
        unsafe {
            let _ = SetWindowPos(
                self.main_hwnd,
                Some(HWND_TOPMOST),
                x_px,
                y_px,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE,
            );
        }
    }

    fn home_idle_screen_rect(&self) -> RectF {
        let live_wings =
            self.state.music_playing || self.state.cam_active || self.state.mic_active;
        let geo = solve_idle_geometry(
            MAIN_CANVAS_W_DIP,
            &self.state.settings,
            live_wings,
            self.state.beat_level,
        );
        geo.primary.translate(self.home_win_x_dip, self.home_win_y_dip)
    }

    fn wake_animation(&mut self) {
        self.last_tick = Instant::now();
        self.anim_timer_active = true;
        self.sync_living_idle_timer();
        // Gunakan VSync DwmFlush secara eksklusif (1 frame tepat per VSync, 0 bentrokan double-tick dengan WM_TIMER 16ms!).
        // Fallback ke SetTimer 16ms HANYA jika thread VSync gagal dibuat.
        if let Some(v) = &self.vsync {
            v.set_active(true);
        } else {
            unsafe {
                let _ = SetTimer(Some(self.main_hwnd), TIMER_DRAG_TICK_ID, 16, None);
            }
        }
    }

    fn stop_animation_if_idle(&mut self) {
        self.anim_timer_active = false;
        if let Some(v) = &self.vsync {
            v.set_active(false);
        } else {
            unsafe {
                let _ = KillTimer(Some(self.main_hwnd), TIMER_DRAG_TICK_ID);
            }
        }
        self.sync_living_idle_timer();
        // Jangan panggil SetProcessWorkingSetSize(-1, -1) saat animasi tutup berakhir agar buka menu berikutnya 0 page-fault stutter;
        // cukup lepas buffer GPU DXGI ringan saja.
        if !self.state.expanded && !self.state.settings_open && !self.state.palette_open {
            self.dev.trim_idle();
        }
    }

    /// Mengatur pulse adaptif super hemat saat idle / pemutaran musik:
    /// - `33 ms` (~30 fps) HANYA saat Garis Cahaya Bloom menerima beat/audio aktif; `150 ms` (0 GPU draw) saat hening.
    /// - `140 ms` (~7 Hz, 0 GPU draw kecuali persis saat baris lirik/detik berganti!) untuk jam lirik real-time di kapsul Idle, panel Musik, & Floating Lyrics.
    /// - `55 ms` (~18 fps) HANYA saat mata companion bergerak mengejar kursor / berkedip / mengantuk `z`; `160 ms` (0 GPU draw) saat diam.
    /// - `0% CPU` saat animasi 60fps aktif atau semua tampilan tidak perlu pembaruan berkala.
    fn sync_living_idle_timer(&mut self) {
        let bloom_vis = !self.state.expanded
            && self.state.drag.can_expand_menu()
            && self.state.is_bloom_visual_active();
        self.sensors.set_bloom_mode(bloom_vis);

        let lyrics_clock_needed = self.state.music_playing
            && ((self.state.settings.idle_lyrics_enabled
                && !self.state.expanded
                && !self.state.idle_bloom_active
                && self.state.drag.can_expand_menu())
                || self.state.floating_lyrics_open
                || (self.state.expanded && self.state.active_page == NotchPage::Music));

        let desired_ms = if self.anim_timer_active {
            0
        } else if bloom_vis && !self.state.settings.reduced_motion {
            let bloom_active = self.state.music_playing
                || self.state.bloom_beat_alpha > 0.004
                || self.state.bloom_beat_level > 0.004;
            if bloom_active {
                BLOOM_BEAT_TICK_MS
            } else if lyrics_clock_needed {
                LYRICS_CLOCK_TICK_MS
            } else {
                BLOOM_SILENT_POLL_MS
            }
        } else if lyrics_clock_needed {
            LYRICS_CLOCK_TICK_MS
        } else if !self.state.expanded
            && self.state.drag.can_expand_menu()
            && !self.state.settings.reduced_motion
            && self.state.settings.show_idle_blink
            && !self.state.music_playing
        {
            let motion_now = self.state.companion.needs_active_idle_render()
                || self.state.center_eyes.active
                || self.state.intro_hello.active
                || self.state.periodic_peek.active;
            if motion_now {
                LIVING_IDLE_TICK_MS
            } else {
                LIVING_IDLE_DORMANT_MS
            }
        } else {
            0
        };

        if desired_ms > 0 {
            if !self.living_idle_armed || self.living_timer_ms != desired_ms {
                unsafe {
                    let _ = SetTimer(
                        Some(self.main_hwnd),
                        TIMER_LIVING_IDLE_ID,
                        desired_ms,
                        None,
                    );
                }
                if !self.living_idle_armed {
                    self.last_living_tick = Instant::now();
                }
                self.living_idle_armed = true;
                self.living_timer_ms = desired_ms;
            }
        } else if self.living_idle_armed {
            unsafe {
                let _ = KillTimer(Some(self.main_hwnd), TIMER_LIVING_IDLE_ID);
            }
            self.living_idle_armed = false;
            self.living_timer_ms = 0;
        }
    }

    fn update_companion_cursor_gaze(&mut self) -> bool {
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return false;
        }
        let (lx, ly) = self.last_gaze_cursor_px;
        if lx != i32::MIN && (pt.x - lx).abs() <= 3 && (pt.y - ly).abs() <= 3 {
            return false;
        }
        self.last_gaze_cursor_px = (pt.x, pt.y);
        let scale = self.scale();
        let notch_cx = (self.home_win_x_dip + MAIN_CANVAS_W_DIP * 0.5) * scale;
        let notch_cy = (self.home_win_y_dip + 18.0) * scale;
        let dx_norm = ((pt.x as f32 - notch_cx) / (480.0 * scale)).clamp(-1.0, 1.0);
        let dy_norm = ((pt.y as f32 - notch_cy) / (440.0 * scale)).clamp(-1.0, 1.0);
        self.state.companion.update_cursor_gaze(dx_norm, dy_norm);
        true
    }

    fn arm_hover_expand_timer(&mut self, delay_ms: u32) {
        if !self.hover_expand_armed {
            unsafe {
                let _ = SetTimer(Some(self.main_hwnd), TIMER_HOVER_EXPAND_ID, delay_ms, None);
            }
            self.hover_expand_armed = true;
        }
    }

    fn cancel_hover_expand_timer(&mut self) {
        if self.hover_expand_armed {
            unsafe {
                let _ = KillTimer(Some(self.main_hwnd), TIMER_HOVER_EXPAND_ID);
            }
            self.hover_expand_armed = false;
        }
    }

    fn arm_hover_close_timer(&mut self) {
        if !self.hover_close_armed {
            unsafe {
                let _ = SetTimer(
                    Some(self.main_hwnd),
                    TIMER_HOVER_CLOSE_ID,
                    HOVER_CLOSE_GRACE_MS,
                    None,
                );
            }
            self.hover_close_armed = true;
        }
    }

    fn cancel_hover_close_timer(&mut self) {
        if self.hover_close_armed {
            unsafe {
                let _ = KillTimer(Some(self.main_hwnd), TIMER_HOVER_CLOSE_ID);
            }
            self.hover_close_armed = false;
        }
    }

    /// Menyalakan poller klik-luar ringan HANYA saat panel sedang terbuka & tidak di-pin (0% CPU saat idle).
    fn sync_expanded_watchers(&mut self) {
        let need_watch = self.state.expanded && !self.state.settings.pinned;
        if need_watch && !self.outside_click_armed {
            unsafe {
                let _ = SetTimer(
                    Some(self.main_hwnd),
                    TIMER_OUTSIDE_CLICK_ID,
                    OUTSIDE_CLICK_POLL_MS,
                    None,
                );
            }
            self.outside_click_armed = true;
        } else if !need_watch && self.outside_click_armed {
            unsafe {
                let _ = KillTimer(Some(self.main_hwnd), TIMER_OUTSIDE_CLICK_ID);
            }
            self.outside_click_armed = false;
        }
        if !self.state.expanded {
            self.cancel_hover_close_timer();
        }
        self.sync_living_idle_timer();
    }

    fn cursor_in_main_hit_area(&self) -> bool {
        let Some(area) = &self.last_hit_area else {
            return false;
        };
        let mut pt = POINT::default();
        let mut wr = RECT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_err() || GetWindowRect(self.main_hwnd, &mut wr).is_err() {
                return false;
            }
        }
        let scale = self.scale();
        let lx = (pt.x - wr.left) as f32 / scale;
        let ly = (pt.y - wr.top) as f32 / scale;
        area.contains(lx, ly)
    }

    fn cursor_in_secondary_window(&self) -> bool {
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return false;
        }
        for hwnd in [self.settings_hwnd, self.palette_hwnd].into_iter().flatten() {
            let mut wr = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut wr) }.is_ok()
                && pt.x >= wr.left
                && pt.x <= wr.right
                && pt.y >= wr.top
                && pt.y <= wr.bottom
            {
                return true;
            }
        }
        self.pro_wins.cursor_inside_any(pt.x, pt.y)
    }

    fn sync_pro_windows(&mut self) {
        let has_photo_widget = self
            .state
            .settings
            .desktop_widgets
            .iter()
            .any(|w| w.kind == DesktopWidgetKind::PhotoGallery);
        self.sensors
            .set_pro_flags(self.state.settings.dock_enabled, has_photo_widget);
        self.pro_wins.sync_all(
            &self.dev,
            self.hinstance,
            self.main_hwnd,
            self.work_area_dip,
            self.dpi,
            &self.state,
        );
    }

    fn trim_idle_memory(&mut self) {
        self.last_trim_at = Instant::now();
        self.dev.trim_idle();
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    fn trim_idle_memory_throttled(&mut self) {
        if self.last_trim_at.elapsed() >= std::time::Duration::from_secs(45) {
            self.trim_idle_memory();
        }
    }

    fn save_settings_if_needed(&self, dirty: bool) {
        if dirty {
            let _ = self.state.settings.save_atomic(&self.config_path);
        }
    }

    fn flush_companion_chime(&mut self) {
        if let Some(chime) = self.state.companion.take_pending_chime() {
            if self.state.quiet_mode {
                return;
            }
            match chime {
                CompanionChime::Adzan => {
                    let custom = self.state.settings.adzan_audio_path.trim();
                    if !custom.is_empty() && PathBuf::from(custom).is_file() {
                        self.sensors
                            .send(SensorCommand::PlayLocalWav(PathBuf::from(custom)));
                    } else {
                        self.sensors.send(SensorCommand::PlayTone(TonePreset::AdzanChime));
                    }
                }
                CompanionChime::SoftReminder => {
                    self.sensors
                        .send(SensorCommand::PlayTone(self.state.settings.tone_preset));
                }
            }
        }
    }

    fn apply_lyrics_result(&mut self, res: LyricsFetchResult) -> bool {
        if res.song_key != self.state.current_song_key() {
            return false;
        }
        self.state.lyrics_lines = res.lines;
        if !self.state.lyrics_lines.is_empty() {
            self.state.lyrics_status = if res.synced {
                LyricsLoadStatus::Synced
            } else {
                LyricsLoadStatus::Plain
            };
            self.lyrics_retry_after = None;
            self.lyrics_retry_count = 0;
            if let Some(line) = self.state.current_lyric_line().map(str::to_string) {
                self.state.lyric_slide.sync_line(&line);
                if !self.state.expanded
                    && self.state.settings.idle_lyrics_enabled
                    && !self.state.settings.reduced_motion
                    && !self.state.idle_bloom_active
                {
                    self.wake_animation();
                }
            }
        } else {
            self.state.lyrics_status = LyricsLoadStatus::NotFound;
            if res.failed && self.lyrics_retry_count < 2 {
                self.lyrics_retry_after = Some(Instant::now() + Duration::from_secs(6));
                self.lyrics_retry_count = self.lyrics_retry_count.saturating_add(1);
            } else {
                self.lyrics_retry_after = None;
            }
        }
        true
    }

    fn maybe_request_lyrics(&mut self, force_retry: bool) {
        let want_lyrics = self.state.settings.lyrics_enabled
            || self.state.settings.idle_lyrics_enabled
            || self.state.music_show_lyrics
            || self.state.floating_lyrics_open;
        if !want_lyrics || !self.state.has_active_media() {
            return;
        }
        let key = self.state.current_song_key();
        if key == "|" {
            return;
        }
        if force_retry || key != self.last_lyrics_req {
            self.last_lyrics_req = key.clone();
            self.lyrics_retry_after = None;
            if force_retry {
                self.lyrics_retry_count = 0;
            }
            self.state.lyrics_song_key = key.clone();
            if self.state.lyrics_lines.is_empty() || force_retry {
                self.state.lyrics_status = LyricsLoadStatus::Loading;
            }
            self.sensors.send(SensorCommand::FetchLyrics {
                song_key: key,
                title: self.state.music_title.clone(),
                artist: self.state.music_artist.clone(),
                duration_ms: self.state.music_duration_ms,
                force_retry,
            });
        }
    }

    fn apply_sensor_snapshot(&mut self, snap: SensorSnapshot) -> bool {
        let mut changed = false;
        if self.state.battery_pct != snap.battery_pct
            || self.state.battery_charging != snap.battery_charging
        {
            self.state.battery_pct = snap.battery_pct;
            self.state.battery_charging = snap.battery_charging;
            changed = true;
        }
        if self.state.cpu_pct != snap.cpu_pct || self.state.ram_pct != snap.ram_pct {
            self.state.cpu_pct = snap.cpu_pct;
            self.state.ram_pct = snap.ram_pct;
            self.state.ram_used_gb = snap.ram_used_gb;
            self.state.ram_total_gb = snap.ram_total_gb;
            if self.state.expanded {
                changed = true;
            }
        }
        if self.state.cam_active != snap.privacy.cam_active
            || self.state.mic_active != snap.privacy.mic_active
            || self.state.cam_app != snap.privacy.cam_app
            || self.state.mic_app != snap.privacy.mic_app
        {
            self.state.cam_active = snap.privacy.cam_active;
            self.state.mic_active = snap.privacy.mic_active;
            self.state.cam_app = snap.privacy.cam_app;
            self.state.mic_app = snap.privacy.mic_app;
            changed = true;
        }

        let new_playing = snap.media.active && snap.media.playing;
        let new_title = if snap.media.active {
            snap.media.title
        } else {
            "Tidak ada media aktif".to_string()
        };
        let new_artist = if snap.media.active {
            snap.media.artist
        } else {
            "Putar Spotify / Browser".to_string()
        };
        let new_progress = if snap.media.duration_ms > 0 {
            (snap.media.position_ms as f32 / snap.media.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let track_changed = snap.media.active
            && (self.state.music_title != new_title || self.state.music_artist != new_artist);
        let media_cleared = !snap.media.active
            && (!self.state.lyrics_lines.is_empty()
                || self.state.lyrics_status != LyricsLoadStatus::Idle);
        let song_started_or_changed = new_playing && (!self.state.music_playing || track_changed);
        let pos_drifted = snap.media.position_ms.abs_diff(self.state.music_position_ms) > 900;
        let duration_changed = self.state.music_duration_ms != snap.media.duration_ms;
        if self.state.music_playing != new_playing
            || track_changed
            || media_cleared
            || pos_drifted
            || duration_changed
            || (self.state.music_progress - new_progress).abs() > 0.01
            || (self.state.beat_level - snap.beat_level).abs() > 0.05
            || self.state.media_art != snap.media.artwork
        {
            self.state.music_playing = new_playing;
            self.state.music_title = new_title;
            self.state.music_artist = new_artist;
            self.state.music_source = snap.media.source_name;
            self.state.music_duration_ms = snap.media.duration_ms;
            if track_changed
                || !new_playing
                || pos_drifted
                || self.state.music_position_ms == 0
                || !snap.media.active
            {
                self.state.music_position_ms = snap.media.position_ms;
            }
            self.state.music_progress = if self.state.music_duration_ms > 0 {
                (self.state.music_position_ms as f32 / self.state.music_duration_ms as f32)
                    .clamp(0.0, 1.0)
            } else {
                new_progress
            };
            self.state.beat_level = snap.beat_level;
            self.state.media_art = snap.media.artwork;
            if track_changed {
                self.state.clear_lyrics_for_new_song();
                self.last_lyrics_req.clear();
                self.lyrics_retry_after = None;
                self.lyrics_retry_count = 0;
            } else if media_cleared {
                self.state.lyrics_lines.clear();
                self.state.lyrics_offset_ms = 0;
                self.state.lyrics_song_key.clear();
                self.state.lyrics_status = LyricsLoadStatus::Idle;
                self.state.lyric_slide.last_line.clear();
                self.state.lyric_slide.slide_t = 1.0;
                self.last_lyrics_req.clear();
                self.lyrics_retry_after = None;
                self.lyrics_retry_count = 0;
            } else if pos_drifted {
                if let Some(line) = self.state.current_lyric_line().map(str::to_string) {
                    self.state.lyric_slide.sync_line(&line);
                }
            }
            if song_started_or_changed && self.state.wake_from_idle_bloom() {
                self.wake_animation();
            }
            changed = true;
        }
        if self.state.audio_apps != snap.audio_apps {
            self.state.audio_apps = snap.audio_apps;
            if self.state.expanded {
                changed = true;
            }
        }
        let total_tokens = snap.claude_tokens_today.saturating_add(snap.codex_tokens_today);
        if self.state.ai_tokens_today != total_tokens
            || self.state.claude_tokens_today != snap.claude_tokens_today
            || self.state.codex_tokens_today != snap.codex_tokens_today
            || (self.state.ai_est_cost_usd - snap.ai_est_cost_usd).abs() > 0.005
            || self.state.codex_limit_pct != snap.codex_limit_pct
        {
            self.state.claude_tokens_today = snap.claude_tokens_today;
            self.state.codex_tokens_today = snap.codex_tokens_today;
            self.state.ai_tokens_today = total_tokens;
            self.state.ai_est_cost_usd = snap.ai_est_cost_usd;
            self.state.codex_limit_pct = snap.codex_limit_pct;
            if self.state.expanded {
                changed = true;
            }
        }
        if let Some(vol) = snap.master_volume_pct {
            if self.state.master_volume_pct != vol {
                self.state.master_volume_pct = vol;
                if self.state.expanded {
                    changed = true;
                }
            }
        }
        if self.state.downloads != snap.downloads {
            self.state.downloads = snap.downloads;
            if self.state.expanded {
                changed = true;
            }
        }
        for item in snap.new_clipboard_items {
            let pushed = match item {
                ClipboardContent::Text(txt) => self.state.clipboard.push_text(txt),
                ClipboardContent::Files(paths) => self.state.clipboard.push_files(paths),
            };
            if pushed {
                self.state.clipboard_page = 0;
                if self.state.expanded {
                    changed = true;
                }
            }
        }
        if !snap.shelf_add_files.is_empty() {
            let added = self.state.shelf.push_paths(&snap.shelf_add_files);
            if added > 0 {
                self.state.shelf_page = 0;
                let _ = self.state.shelf.save_atomic(&self.shelf_path);
                self.state.on_files_dropped_feedback();
                changed = true;
            }
        }

        // --- Focus Guard + Screen Time ---
        if self.state.guard.blocker.hosts_applied != snap.guard_hosts_applied
            || self.state.guard.blocker.helper_installed != snap.guard_helper_installed
            || self.state.guard_lock_remaining_secs != snap.guard_lock_remaining_secs
        {
            self.state.guard.blocker.hosts_applied = snap.guard_hosts_applied;
            self.state.guard.blocker.helper_installed = snap.guard_helper_installed;
            self.state.guard_lock_remaining_secs = snap.guard_lock_remaining_secs;
            if self.state.expanded {
                changed = true;
            }
        }
        if let Some(st) = snap.screen_time {
            self.state.screen_time = Some(st);
            if self.state.expanded && self.state.active_page == NotchPage::Focus {
                changed = true;
            }
        }
        if let Some(alert) = snap.guard_alert {
            let today = Local::now().format("%Y-%m-%d").to_string();
            self.state.guard.record_alert(&today);
            let _ = self.state.guard.save_atomic(&self.guard_path);
            self.state.guard_alert = Some(alert);
            self.state.set_expanded(true);
            self.sensors.send(SensorCommand::PlayTone(self.state.settings.tone_preset));
            changed = true;
        }

        // --- Cuaca, Lirik LRCLIB, Kurs, OCR, Color, LAN QR, AI BYOK, WA Call, Launcher, Dock ---
        if let Some((temp, desc)) = snap.weather_update {
            self.state.weather_temp_c = temp;
            self.state.weather_desc = desc;
            changed = true;
        }
        if let Some(lres) = snap.lyrics_update {
            if self.apply_lyrics_result(lres) {
                changed = true;
            }
        }
        self.maybe_request_lyrics(false);
        if let Some(rates) = snap.rates_update {
            self.state.finance.rates_per_usd = rates;
            let _ = self.state.finance.save_atomic(&self.finance_path);
            changed = true;
        }
        if let Some(ocr) = snap.ocr_result {
            self.state.last_ocr_text = ocr;
            changed = true;
        }
        if let Some(hex) = snap.picked_color_hex {
            self.state.record_picked_color(&hex);
            changed = true;
        }
        if self.state.lan_transfer_active != snap.lan_active {
            self.state.lan_transfer_active = snap.lan_active;
            changed = true;
        }
        if let Some(url) = snap.lan_url {
            if self.state.lan_transfer_url != url {
                self.state.lan_qr = encode_qr(&url);
                self.state.lan_transfer_url = url;
                changed = true;
            }
        }
        if !snap.lan_new_files.is_empty() {
            for p in &snap.lan_new_files {
                self.state.shelf.push_path(p);
                self.state.lan_received_count = self.state.lan_received_count.saturating_add(1);
            }
            let _ = self.state.shelf.save_atomic(&self.shelf_path);
            if self.state.wake_from_idle_bloom() {
                self.wake_animation();
            }
            changed = true;
        }
        if self.state.ai_key_configured != snap.ai_key_configured {
            self.state.ai_key_configured = snap.ai_key_configured;
            changed = true;
        }
        if let Some(reply) = snap.ai_reply {
            self.state.ai_reply_preview = reply;
            changed = true;
        }
        if self.state.wa_incoming_caller != snap.wa_caller {
            let incoming_now = snap.wa_caller.is_some();
            self.state.wa_incoming_caller = snap.wa_caller;
            if incoming_now && self.state.wake_from_idle_bloom() {
                self.wake_animation();
            }
            changed = true;
        }
        if let Some(apps) = snap.launcher_apps {
            self.state.launcher_apps = apps;
            if self.state.expanded || self.state.launchpad_open || self.state.settings_open {
                changed = true;
            }
        }
        if let Some(dock_items) = snap.dock_items {
            if self.state.dock_items != dock_items {
                self.state.dock_items = dock_items;
                if self.state.settings.dock_enabled {
                    self.sync_pro_windows();
                }
            }
        }
        if let (Some(app_n), Some(title_n)) = (snap.active_window_app, snap.active_window_title) {
            let menus_changed = snap
                .active_window_menus
                .as_ref()
                .is_some_and(|m| m != &self.state.active_window_menus);
            if self.state.active_window_app != app_n
                || self.state.active_window_title != title_n
                || menus_changed
            {
                self.state.active_window_app = app_n;
                self.state.active_window_title = title_n;
                if let Some(menus) = snap.active_window_menus {
                    self.state.active_window_menus = menus;
                }
                if self.state.settings.topbar_enabled {
                    self.sync_pro_windows();
                }
            }
        }
        if let Some(dl_entries) = snap.dock_downloads_entries {
            self.state.dock_downloads_entries = dl_entries;
            if self.state.dock_stack_open.is_some() || self.state.settings_open {
                changed = true;
            }
        }
        if let Some(rb) = snap.recycle_bin_stats {
            if self.state.recycle_bin_stats != rb {
                self.state.recycle_bin_stats = rb;
                if self.state.settings.dock_enabled || self.state.settings_open {
                    self.sync_pro_windows();
                    changed = true;
                }
            }
        }
        if let Some(profs) = snap.browser_profiles {
            self.state.browser_profiles = profs;
            if self.state.settings_open {
                changed = true;
            }
        }
        if let Some(photo) = snap.widget_photo {
            self.state.widget_photo = Some(photo);
            if !self.state.settings.desktop_widgets.is_empty() {
                self.sync_pro_windows();
            }
        }
        if self.state.voice_memo_recording != snap.voice_memo_recording {
            self.state.voice_memo_recording = snap.voice_memo_recording;
            if !snap.voice_memo_recording {
                self.state.voice_memo_secs = 0;
            }
            changed = true;
        }
        if let Some(saved) = snap.voice_memo_saved {
            self.state.last_voice_memo = saved;
            changed = true;
        }
        if let Some((notifs, is_initial)) = snap.windows_notifications {
            if self.state.on_windows_notifications(notifs, is_initial) {
                self.wake_animation();
                changed = true;
            }
        }
        if let Some(toast) = snap.toast_message {
            self.state.status_toast = Some(toast);
            changed = true;
        }

        if changed
            && (self.state.floating_lyrics_open
                || self.state.standby_open
                || self.state.launchpad_open
                || self.state.cc_flyout_open
                || self.state.dock_stack_open.is_some()
                || self.state.settings.topbar_enabled
                || !self.state.settings.desktop_widgets.is_empty())
        {
            self.sync_pro_windows();
        }
        changed
    }

    fn dispatch_action(&mut self, action: UiAction) {
        match action {
            UiAction::QuitApp => {
                let _ = restore_default_banners_now();
                unsafe {
                    PostQuitMessage(0);
                }
                return;
            }
            UiAction::OpenSettings => {
                self.open_settings_window();
                return;
            }
            UiAction::OpenPalette => {
                self.open_palette_window();
                return;
            }
            UiAction::ClosePalette => {
                self.close_palette_window();
                return;
            }
            UiAction::MediaPrev => {
                self.sensors.send(SensorCommand::Media(MediaCommand::Previous));
                return;
            }
            UiAction::MediaTogglePlay => {
                self.sensors
                    .send(SensorCommand::Media(MediaCommand::TogglePlayPause));
                return;
            }
            UiAction::MediaNext => {
                self.sensors.send(SensorCommand::Media(MediaCommand::Next));
                return;
            }
            UiAction::AudioToggleMute(idx) => {
                if let Some(app) = self.state.audio_apps.get(idx) {
                    self.sensors.send(SensorCommand::ToggleMutePid(app.pid));
                }
                return;
            }
            UiAction::ShelfOpen(idx) => {
                if let Some(item) = self.state.shelf.items.get(idx).cloned() {
                    if Path::new(&item.path).exists() {
                        let _ = std::process::Command::new("explorer.exe")
                            .raw_arg(format!("/select,\"{}\"", item.path))
                            .spawn();
                    } else {
                        self.state.status_toast = Some(format!(
                            "Berkas tidak ditemukan: {}",
                            item.name
                        ));
                        self.render_main();
                    }
                }
                return;
            }
            UiAction::ShelfCopyFile(idx) => {
                if let Some(item) = self.state.shelf.items.get(idx) {
                    self.sensors
                        .send(SensorCommand::CopyClipboardFiles(vec![PathBuf::from(
                            &item.path,
                        )]));
                }
                return;
            }
            UiAction::ShelfCopyAll => {
                let paths = self.state.shelf.all_paths();
                if paths.is_empty() {
                    self.state.status_toast = Some("Rak File kosong".to_string());
                    self.render_main();
                } else {
                    self.sensors.send(SensorCommand::CopyClipboardFiles(paths));
                }
                return;
            }
            UiAction::ShelfAddFromClipboard => {
                self.sensors.send(SensorCommand::ReadClipboardToShelf);
                return;
            }
            UiAction::ClipboardCopy(idx) => {
                if let Some(entry) = self.state.clipboard.entries.get(idx).cloned() {
                    match entry {
                        ClipboardItem::Text(txt) => {
                            self.sensors.send(SensorCommand::CopyClipboard(txt));
                        }
                        ClipboardItem::Files(paths) => {
                            let bufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
                            self.sensors.send(SensorCommand::CopyClipboardFiles(bufs));
                        }
                    }
                }
                return;
            }
            UiAction::ClipboardRefreshNow => {
                self.sensors.send(SensorCommand::RefreshClipboardNow);
                return;
            }
            UiAction::MasterVolumeStep(delta) => {
                self.sensors.send(SensorCommand::StepMasterVolume(delta));
                return;
            }
            UiAction::BrightnessStep(delta) => {
                let next = (i16::from(self.state.brightness_pct) + i16::from(delta)).clamp(10, 100) as u8;
                self.state.brightness_pct = next;
                self.sensors.send(SensorCommand::SetBrightness(next));
                return;
            }
            UiAction::PlayTestTone => {
                self.sensors
                    .send(SensorCommand::PlayTone(self.state.settings.tone_preset));
                return;
            }
            UiAction::GuardAddDomainFromClipboard => {
                let cand = read_clipboard_text_now()
                    .or_else(|| self.state.clipboard.first_text().map(str::to_string))
                    .unwrap_or_default();
                match self.state.guard.add_domain(&cand) {
                    Ok(dom) => {
                        let _ = self.state.guard.save_atomic(&self.guard_path);
                        self.sensors.send(SensorCommand::UpdateGuardConfig {
                            doc: Box::new(self.state.guard.clone()),
                            screen_time_enabled: self.state.settings.guard_screen_time_enabled,
                        });
                        self.sensors.send(SensorCommand::SyncGuardHosts);
                        self.state.status_toast = Some(format!("Situs {dom} diblokir"));
                    }
                    Err(e) => {
                        self.state.status_toast = Some(format!("Salin domain valid dulu: {e}"));
                    }
                }
                self.render_main();
                self.render_settings();
                return;
            }
            UiAction::GuardInstallHostsHelper => {
                let _ = self.state.guard.save_atomic(&self.guard_path);
                if self.state.guard.blocker.helper_installed {
                    self.sensors.send(SensorCommand::SyncGuardHosts);
                } else {
                    self.sensors
                        .send(SensorCommand::InstallGuardHelper(self.guard_path.clone()));
                }
                return;
            }
            UiAction::ShelfCompressZip => {
                let paths: Vec<PathBuf> = self
                    .state
                    .shelf
                    .items
                    .iter()
                    .map(|i| PathBuf::from(&i.path))
                    .collect();
                if !paths.is_empty() {
                    self.sensors.send(SensorCommand::CompressShelfZip(paths));
                }
                return;
            }
            UiAction::ShelfConvertFirst => {
                if let Some(first) = self.state.shelf.items.first() {
                    self.sensors
                        .send(SensorCommand::ConvertShelfFirst(PathBuf::from(&first.path)));
                }
                return;
            }
            UiAction::NoteAddFromClipboard => {
                if let Some(txt) = read_clipboard_text_now()
                    .or_else(|| self.state.clipboard.first_text().map(str::to_string))
                {
                    if self.state.notes.add_quick_note(&txt, now_ms()) {
                        let _ = self.state.notes.save_atomic(&self.notes_path);
                        self.state.status_toast = Some("Catatan baru disimpan dari clipboard".to_string());
                        self.render_main();
                        self.sync_pro_windows();
                    }
                } else {
                    self.state.status_toast = Some("Salin teks dulu untuk tambah catatan".to_string());
                    self.render_main();
                }
                return;
            }
            UiAction::ToolScreenSnipOcr => {
                // Tutup notch sejenak lalu tangkap layar penuh untuk overlay Snip wilayah interaktif
                self.state.set_expanded(false);
                self.state.expand_spring.snap(0.0);
                self.render_main();
                if let Ok((sw, sh, bgra)) = capture_primary_screen_bgra() {
                    self.pro_wins.open_snip(
                        &self.dev,
                        self.hinstance,
                        self.dpi,
                        sw,
                        sh,
                        bgra,
                        &self.state,
                    );
                } else {
                    self.sensors.send(SensorCommand::RunScreenSnipOcr);
                }
                return;
            }
            UiAction::ToolColorPicker => {
                self.state.set_expanded(false);
                self.state.expand_spring.snap(0.0);
                self.render_main();
                let mut pt = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                }
                let scale = self.scale();
                if let Ok((sw, sh, bgra)) = capture_primary_screen_bgra() {
                    self.pro_wins.open_color_picker(
                        &self.dev,
                        self.hinstance,
                        self.dpi,
                        sw,
                        sh,
                        bgra,
                        (pt.x as f32) / scale,
                        (pt.y as f32) / scale,
                        &self.state,
                    );
                } else {
                    self.sensors.send(SensorCommand::PickCursorColor);
                }
                return;
            }
            UiAction::SubmitInlineInput => {
                self.submit_inline_input();
                return;
            }
            UiAction::ToggleVoiceMemo => {
                self.sensors.send(SensorCommand::ToggleVoiceMemo);
                return;
            }
            UiAction::OpenDownloadsFolder => {
                open_downloads_folder();
                return;
            }
            UiAction::OpenRecycleBin => {
                open_recycle_bin();
                return;
            }
            UiAction::ImportIcsFromClipboard => {
                let raw = read_clipboard_text_now()
                    .or_else(|| self.state.clipboard.first_text().map(str::to_string))
                    .unwrap_or_default();
                let events = parse_ics_events(&raw);
                if events.is_empty() {
                    self.state.status_toast =
                        Some("Salin isi berkas .ics (BEGIN:VCALENDAR) dulu".to_string());
                } else {
                    let ics_path = default_ics_path();
                    if let Some(p) = ics_path.parent() {
                        let _ = std::fs::create_dir_all(p);
                    }
                    let _ = std::fs::write(&ics_path, &raw);
                    let cnt = events.len();
                    self.state.calendar_events = events;
                    self.state.status_toast = Some(format!("{cnt} acara .ics berhasil diimpor"));
                }
                self.render_main();
                return;
            }
            UiAction::LaunchpadActivate(idx) => {
                if let Some(app) = self.state.launcher_apps.get(idx) {
                    let _ = launch_path(&app.path);
                }
                self.state.launchpad_open = false;
                self.sync_pro_windows();
                return;
            }
            UiAction::PrompterLoadClipboard => {
                if let Some(txt) = read_clipboard_text_now()
                    .or_else(|| self.state.clipboard.first_text().map(str::to_string))
                {
                    self.state.prompter.set_script(&txt);
                    let _ = self.state.prompter.save(&self.prompter_path);
                    self.sync_pro_windows();
                }
                return;
            }
            UiAction::ToolCameraMirror => {
                open_camera_mirror();
                return;
            }
            UiAction::ToolDictationTrigger => {
                trigger_voice_dictation();
                return;
            }
            UiAction::ToolToggleLanTransfer => {
                let next = !self.state.lan_transfer_active;
                self.sensors.send(SensorCommand::ToggleLanTransfer(next));
                return;
            }
            UiAction::ToolAiAskClipboard => {
                self.sensors.send(SensorCommand::AskAiFromClipboard {
                    mode: self.state.settings.ai_mode,
                    fast_model: self.state.settings.ai_model_fast,
                });
                return;
            }
            UiAction::ToolAiSaveKeyFromClipboard => {
                self.sensors.send(SensorCommand::SaveAiKeyFromClipboard);
                return;
            }
            UiAction::FinanceRefreshRates => {
                self.sensors.send(SensorCommand::RefreshCurrencyRates);
                return;
            }
            UiAction::LaunchApp(idx) => {
                if let Some(app) = self.state.launcher_apps.get(idx) {
                    let _ = launch_path(&app.path);
                }
                return;
            }
            UiAction::DockActivateItem(idx) => {
                if let Some(item) = self.state.dock_items.get(idx) {
                    activate_dock_item(item.hwnd, &item.target);
                }
                self.state.dock_preview_item = None;
                self.sync_pro_windows();
                return;
            }
            UiAction::DockMinimizeItem(idx) => {
                if let Some(item) = self.state.dock_items.get(idx) {
                    minimize_hwnd(item.hwnd);
                }
                self.state.dock_preview_item = None;
                self.sensors.send(SensorCommand::RefreshDockItems(
                    self.state.settings.dock_pinned.clone(),
                ));
                self.sync_pro_windows();
                return;
            }
            UiAction::DockCloseItem(idx) => {
                if let Some(item) = self.state.dock_items.get(idx) {
                    close_hwnd(item.hwnd);
                }
                self.state.dock_preview_item = None;
                self.sensors.send(SensorCommand::RefreshDockItems(
                    self.state.settings.dock_pinned.clone(),
                ));
                self.sync_pro_windows();
                return;
            }
            UiAction::DockOpenDownloadEntry(idx) => {
                if let Some(ent) = self.state.dock_downloads_entries.get(idx) {
                    let _ = launch_path(&ent.path);
                }
                self.state.dock_stack_open = None;
                self.sync_pro_windows();
                return;
            }
            UiAction::DockEmptyRecycleBin => {
                self.sensors.send(SensorCommand::EmptyRecycleBin);
                self.state.dock_stack_open = None;
                self.sync_pro_windows();
                return;
            }
            UiAction::ApplyProceduralWallpaper => {
                self.sensors.send(SensorCommand::ApplyWallpaper {
                    kind: self.state.settings.wallpaper_kind,
                    grain: self.state.settings.wallpaper_grain,
                });
                return;
            }
            UiAction::ControlCenterLockPc => {
                self.state.cc_flyout_open = false;
                self.sync_pro_windows();
                lock_workstation();
                return;
            }
            UiAction::ControlCenterSleepPc => {
                self.state.cc_flyout_open = false;
                self.sync_pro_windows();
                sleep_pc();
                return;
            }
            UiAction::ControlCenterRestartPc => {
                self.state.cc_flyout_open = false;
                self.sync_pro_windows();
                restart_pc();
                return;
            }
            UiAction::ControlCenterNightLight => {
                open_ms_settings("ms-settings:nightlight");
                return;
            }
            UiAction::ControlCenterOpenWifi => {
                open_ms_settings("ms-settings:network-wifi");
                return;
            }
            UiAction::ControlCenterOpenBluetooth => {
                open_ms_settings("ms-settings:bluetooth");
                return;
            }
            UiAction::ExportLayoutJson => {
                let path = std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("Documents")
                    .join("Lumen-tata-letak.json");
                match self.state.settings.export_pro_layout_json() {
                    Ok(json) => {
                        if let Some(p) = path.parent() {
                            let _ = std::fs::create_dir_all(p);
                        }
                        if std::fs::write(&path, json).is_ok() {
                            self.state.status_toast =
                                Some("Tata letak Pro diekspor ke Documents".to_string());
                        }
                    }
                    Err(e) => self.state.status_toast = Some(e.to_string()),
                }
                self.render_main();
                self.render_settings();
                return;
            }
            UiAction::ImportLayoutJson => {
                let path = std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("Documents")
                    .join("Lumen-tata-letak.json");
                match std::fs::read_to_string(&path)
                    .map_err(|e| format!("File tata letak tidak ditemukan: {e}"))
                    .and_then(|raw| self.state.settings.import_pro_layout_json(&raw))
                {
                    Ok(cnt) => {
                        self.save_settings_if_needed(true);
                        self.sensors.send(SensorCommand::SetTopBarPolling(
                            self.state.settings.topbar_enabled,
                        ));
                        if self.state.settings.dock_enabled {
                            self.sensors.send(SensorCommand::RefreshDockItems(
                                self.state.settings.dock_pinned.clone(),
                            ));
                        }
                        self.state.status_toast =
                            Some(format!("Tata letak Pro dipulihkan ({cnt} widget)"));
                    }
                    Err(e) => self.state.status_toast = Some(e),
                }
                self.sync_pro_windows();
                self.render_main();
                self.render_settings();
                return;
            }
            _ => {}
        }

        let prev_banners = self.state.settings.hide_windows_banners;
        let prev_ambient = self.state.settings.ambient_sound;
        let prev_taskbar = self.state.settings.dock_hide_taskbar;
        let prev_autostart = self.state.settings.start_with_windows;
        let prev_topbar = self.state.settings.topbar_enabled;

        let dirty = self.state.dispatch(action);
        self.save_settings_if_needed(dirty);
        if matches!(
            action,
            UiAction::ToggleLyricsMode
                | UiAction::ToggleIdleLyrics
                | UiAction::ToggleFloatingLyrics
                | UiAction::LyricsReload
        ) {
            let force = matches!(action, UiAction::LyricsReload);
            if force {
                self.last_lyrics_req.clear();
            }
            self.maybe_request_lyrics(force);
            self.sync_living_idle_timer();
        }
        if matches!(action, UiAction::SelectRecentColor(_)) {
            self.sensors
                .send(SensorCommand::CopyClipboard(self.state.last_picked_color_hex.clone()));
        }
        if matches!(
            action,
            UiAction::PreviewIntroHello
                | UiAction::PreviewCenterEyesHai
                | UiAction::CompanionTestWindowsNotif
                | UiAction::ToggleInlinePrompter
                | UiAction::PrompterTogglePlay
        ) {
            self.wake_animation();
        }
        if matches!(action, UiAction::OpenGuardSettings | UiAction::OpenLauncherSettings) {
            self.open_settings_window();
            if matches!(action, UiAction::OpenLauncherSettings) {
                self.sensors.send(SensorCommand::RefreshLauncherApps);
            }
        }
        if matches!(action, UiAction::ControlCenterSetVolumePct(_)) {
            self.sensors
                .send(SensorCommand::SetMasterVolumePct(self.state.master_volume_pct));
        }
        if matches!(action, UiAction::ControlCenterSetBrightnessPct(_)) {
            self.sensors
                .send(SensorCommand::SetBrightness(self.state.brightness_pct));
        }
        if let UiAction::ControlCenterSetProjection(mode) = action {
            self.sensors.send(SensorCommand::SetDisplayProjection(mode));
        }
        if matches!(action, UiAction::DockToggleStack(_)) && self.state.dock_stack_open.is_some() {
            self.sensors.send(SensorCommand::RefreshProExtras);
        }
        if matches!(action, UiAction::OpenInlineInput(_)) {
            unsafe {
                let _ = SetForegroundWindow(self.main_hwnd);
            }
        }
        if matches!(
            action,
            UiAction::PomodoroToggle
                | UiAction::PomodoroReset
                | UiAction::StreakCheckIn
                | UiAction::WaterAdd250
                | UiAction::Eye20Toggle
        ) {
            let _ = self.state.wellness.save_atomic(&self.wellness_path);
        }
        if matches!(
            action,
            UiAction::GuardToggleEnabled
                | UiAction::GuardToggleAntiPorn
                | UiAction::GuardCycleStrictMode
                | UiAction::GuardSetStrictMode(_)
                | UiAction::GuardCancelPending
                | UiAction::GuardRemoveCustomDomain(_)
                | UiAction::GuardRemoveCustomKeyword(_)
                | UiAction::GuardRemoveVisibleRow(_)
                | UiAction::SettingsSubmitGuardAdd
                | UiAction::StreakResisted
                | UiAction::StreakRelapse
        ) {
            let _ = self.state.guard.save_atomic(&self.guard_path);
            self.sensors.send(SensorCommand::UpdateGuardConfig {
                doc: Box::new(self.state.guard.clone()),
                screen_time_enabled: self.state.settings.guard_screen_time_enabled,
            });
            if matches!(
                action,
                UiAction::GuardToggleEnabled
                    | UiAction::GuardToggleAntiPorn
                    | UiAction::GuardCancelPending
                    | UiAction::GuardRemoveCustomDomain(_)
                    | UiAction::GuardRemoveVisibleRow(_)
                    | UiAction::SettingsSubmitGuardAdd
            ) {
                self.sensors.send(SensorCommand::SyncGuardHosts);
            }
        }
        if self.state.settings.start_with_windows != prev_autostart {
            match set_start_with_windows(self.state.settings.start_with_windows) {
                Ok(()) => {
                    self.state.status_toast = Some(if self.state.settings.start_with_windows {
                        "Autostart Windows diaktifkan".to_string()
                    } else {
                        "Autostart Windows dimatikan".to_string()
                    });
                }
                Err(e) => {
                    self.state.settings.start_with_windows = prev_autostart;
                    self.state.status_toast = Some(e);
                }
            }
        }
        if self.state.settings.topbar_enabled != prev_topbar {
            self.sensors
                .send(SensorCommand::SetTopBarPolling(self.state.settings.topbar_enabled));
        }
        if matches!(action, UiAction::ToggleLaunchpad) && self.state.launchpad_open {
            self.sensors.send(SensorCommand::RefreshLauncherApps);
        }
        if matches!(
            action,
            UiAction::NoteToggleTask(_) | UiAction::NoteCycleActive | UiAction::NoteToggleSticky
        ) {
            let _ = self.state.notes.save_atomic(&self.notes_path);
        }
        if matches!(
            action,
            UiAction::FinanceAddExpense50k
                | UiAction::FinanceAddIncome100k
                | UiAction::FinanceCycleCurrency
        ) {
            let _ = self.state.finance.save_atomic(&self.finance_path);
        }
        if matches!(
            action,
            UiAction::ShelfClear | UiAction::ShelfRemove(_) | UiAction::ClipboardSendToShelf(_)
        ) {
            let _ = self.state.shelf.save_atomic(&self.shelf_path);
        }
        if self.state.settings.hide_windows_banners != prev_banners {
            self.sensors.send(SensorCommand::SetHideWindowsBanners(
                self.state.settings.hide_windows_banners,
            ));
        }
        if self.state.settings.ambient_sound != prev_ambient {
            self.sensors
                .send(SensorCommand::SetAmbientSound(self.state.settings.ambient_sound));
        }
        if self.state.settings.dock_hide_taskbar != prev_taskbar {
            self.sensors.send(SensorCommand::SetTaskbarHidden(
                self.state.settings.dock_hide_taskbar,
            ));
        }
        if matches!(action, UiAction::ToggleDock | UiAction::DockTogglePinItem(_))
            && self.state.settings.dock_enabled
        {
            self.sensors.send(SensorCommand::RefreshDockItems(
                self.state.settings.dock_pinned.clone(),
            ));
        }
        if matches!(
            action,
            UiAction::CompanionTestPrayerReminder
                | UiAction::CompanionTestGreeting
                | UiAction::CompanionTestTypingCare
                | UiAction::CompanionTestMusic
                | UiAction::CompanionTestWater
        ) {
            self.flush_companion_chime();
        }
        if matches!(action, UiAction::PreviewIdleBloom) {
            self.last_input_tick_dw = query_user_input_idle().1;
            self.bloom_wake_grace_ticks = 22;
        }
        self.sensors.set_expanded(self.state.expanded);
        self.sync_expanded_watchers();
        self.sync_window_position();
        self.wake_animation();
        self.render_main();
        self.render_settings();
        self.render_palette();
        self.sync_pro_windows();
    }

    fn submit_inline_input(&mut self) {
        let Some(inp) = self.state.inline_input.take() else {
            return;
        };
        let raw = inp.text.trim().to_string();
        if raw.is_empty() {
            self.render_main();
            return;
        }
        match inp.mode {
            InlineInputMode::GuardAddDomain => match self.state.guard.add_domain(&raw) {
                Ok(dom) => {
                    let _ = self.state.guard.save_atomic(&self.guard_path);
                    self.sensors.send(SensorCommand::UpdateGuardConfig {
                        doc: Box::new(self.state.guard.clone()),
                        screen_time_enabled: self.state.settings.guard_screen_time_enabled,
                    });
                    self.sensors.send(SensorCommand::SyncGuardHosts);
                    self.state.status_toast = Some(format!("Situs {dom} diblokir"));
                }
                Err(e) => {
                    self.state.status_toast = Some(format!("Domain tidak valid: {e}"));
                }
            },
            InlineInputMode::GuardAddKeyword => match self.state.guard.add_keyword(&raw) {
                Ok(kw) => {
                    let _ = self.state.guard.save_atomic(&self.guard_path);
                    self.sensors.send(SensorCommand::UpdateGuardConfig {
                        doc: Box::new(self.state.guard.clone()),
                        screen_time_enabled: self.state.settings.guard_screen_time_enabled,
                    });
                    self.state.status_toast = Some(format!("Kata kunci \"{kw}\" diblokir"));
                }
                Err(e) => {
                    self.state.status_toast = Some(format!("Kata kunci tidak valid: {e}"));
                }
            },
            InlineInputMode::NoteAddTask => {
                if self.state.notes.add_quick_note(&raw, now_ms()) {
                    let _ = self.state.notes.save_atomic(&self.notes_path);
                    self.state.status_toast = Some("Tugas/catatan baru tersimpan".to_string());
                }
            }
            InlineInputMode::FinanceAddEntry => {
                if let Some((kind, amt, label)) = parse_quick_finance_input(&raw) {
                    let d = Local::now().format("%Y-%m-%d").to_string();
                    self.state.finance.add_entry(kind, amt, &label, &d);
                    let _ = self.state.finance.save_atomic(&self.finance_path);
                    self.state.status_toast = Some(format!("Tercatat: {label}"));
                } else {
                    self.state.status_toast =
                        Some("Format contoh: -25000 kopi atau +150000 proyek".to_string());
                }
            }
            InlineInputMode::AiAskPrompt => {
                self.sensors.send(SensorCommand::AskAiPrompt {
                    prompt: raw,
                    mode: self.state.settings.ai_mode,
                    fast_model: self.state.settings.ai_model_fast,
                });
                self.state.status_toast = Some("Mengirim pertanyaan ke Gemini...".to_string());
            }
            InlineInputMode::AiSetApiKey => {
                self.sensors.send(SensorCommand::SaveAiKeyDirect(raw));
            }
        }
        self.render_main();
        self.render_settings();
        self.sync_pro_windows();
    }

    fn open_settings_window(&mut self) {
        self.state.settings_open = true;
        if let Some(hwnd) = self.settings_hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
            self.render_settings();
            return;
        }
        let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
            return;
        };
        let rect = compute_settings_window_rect(self.work_area_dip, self.dpi);

        if let Ok(hwnd) = unsafe {
            CreateWindowExW(
                SETTINGS_EX_STYLE,
                CLASS_SETTINGS,
                w!("Lumen Notch — Pengaturan"),
                SETTINGS_STYLE,
                rect.outer_x_px,
                rect.outer_y_px,
                rect.outer_w_px,
                rect.outer_h_px,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
        } {
            let dpi = unsafe { GetDpiForWindow(hwnd) as f32 }.max(96.0);
            let mut client = RECT::default();
            let (cw, ch) = if unsafe { GetClientRect(hwnd, &mut client).is_ok() }
                && client.right > client.left
                && client.bottom > client.top
            {
                (
                    (client.right - client.left) as u32,
                    (client.bottom - client.top) as u32,
                )
            } else {
                (rect.client_w_px, rect.client_h_px)
            };
            if let Ok(surface) = LiveSurface::new(&self.dev, hwnd, cw, ch, dpi) {
                apply_titlebar_theme(hwnd, self.state.settings.theme);
                self.settings_hwnd = Some(hwnd);
                self.settings_surface = Some(surface);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                }
                self.render_settings();
            }
        }
    }

    fn render_settings(&mut self) {
        let Some(surface) = &self.settings_surface else {
            return;
        };
        if let Some(hwnd) = self.settings_hwnd {
            apply_titlebar_theme(hwnd, self.state.settings.theme);
        }
        self.settings_hits.clear();
        let palette = ThemePalette::resolve(
            self.state.settings.material,
            self.state.settings.theme,
            100,
        );
        surface.begin_draw(&self.dev);
        let canvas = Canvas::new(&self.dev, self.state.settings.language.is_rtl());
        render_settings_window(
            &canvas,
            SETTINGS_W_DIP,
            SETTINGS_H_DIP,
            &self.state,
            &palette,
            &mut self.settings_hits,
        );
        let _ = surface.end_draw_and_present(&self.dev);
    }

    fn open_palette_window(&mut self) {
        self.state.palette_open = true;
        self.state.palette_query.clear();
        self.state.palette_selected = 0;

        if let Some(hwnd) = self.palette_hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
            self.render_palette();
            return;
        }
        let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
            return;
        };
        let scale = self.scale();
        let w_px = (PALETTE_W_DIP * scale).round() as i32;
        let h_px = (PALETTE_H_DIP * scale).round() as i32;
        let x_px = ((self.work_area_dip.center_x() - PALETTE_W_DIP * 0.5) * scale).round() as i32;
        let y_px = ((self.work_area_dip.y + 120.0) * scale).round() as i32;

        if let Ok(hwnd) = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                CLASS_PALETTE,
                w!("Lumen Notch Command Palette"),
                WS_POPUP,
                x_px,
                y_px,
                w_px,
                h_px,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
        } {
            let dpi = unsafe { GetDpiForWindow(hwnd) as f32 }.max(96.0);
            if let Ok(surface) =
                LiveSurface::new(&self.dev, hwnd, w_px as u32, h_px as u32, dpi)
            {
                self.palette_hwnd = Some(hwnd);
                self.palette_surface = Some(surface);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                }
                self.render_palette();
            }
        }
    }

    fn close_palette_window(&mut self) {
        self.state.palette_open = false;
        if let Some(hwnd) = self.palette_hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        if !self.state.expanded && !self.state.settings_open {
            self.trim_idle_memory();
        }
    }

    fn render_palette(&mut self) {
        if !self.state.palette_open {
            return;
        }
        let Some(surface) = &self.palette_surface else {
            return;
        };
        self.palette_hits.clear();
        let palette = ThemePalette::resolve(
            self.state.settings.material,
            self.state.settings.theme,
            98,
        );
        surface.begin_draw(&self.dev);
        let canvas = Canvas::new(&self.dev, self.state.settings.language.is_rtl());
        render_palette_window(
            &canvas,
            PALETTE_W_DIP,
            PALETTE_H_DIP,
            &self.state,
            &palette,
            &mut self.palette_hits,
        );
        let _ = surface.end_draw_and_present(&self.dev);
    }
}

fn with_cell_mut<T, F, R>(cell: &RefCell<Option<T>>, f: F) -> Option<R>
where
    F: FnOnce(&mut T) -> R,
{
    let Ok(mut borrow) = cell.try_borrow_mut() else {
        return None;
    };
    borrow.as_mut().map(f)
}

fn with_app<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut AppRuntime) -> R,
{
    APP.with(|cell| with_cell_mut(cell, f))
}

fn register_classes(hinstance: windows::Win32::Foundation::HMODULE) -> Result<()> {
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW)? };
    for (name, proc) in [
        (CLASS_MAIN, main_wnd_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
        (CLASS_SETTINGS, settings_wnd_proc),
        (CLASS_PALETTE, palette_wnd_proc),
    ] {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: name,
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
    }
    Ok(())
}

fn titlebar_dark_mode_value(theme: ThemeMode) -> i32 {
    match theme {
        ThemeMode::Dark => 1,
        ThemeMode::Light => 0,
    }
}

fn apply_titlebar_theme(hwnd: HWND, theme: ThemeMode) {
    let val = titlebar_dark_mode_value(theme);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn monitor_work_area_and_dpi(mon: HMONITOR) -> (RECT, f32) {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GetMonitorInfoW(mon, &mut info).as_bool() };
    let rect = if ok {
        info.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    };
    let mut dpi_x = 0u32;
    let mut dpi_y = 0u32;
    let dpi = unsafe {
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x >= 96 {
            dpi_x as f32
        } else {
            GetDpiForSystem().max(96) as f32
        }
    };
    (rect, dpi)
}

fn primary_work_area_and_dpi() -> (RECT, f32) {
    let mon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    monitor_work_area_and_dpi(mon)
}

fn sync_clock(state: &mut ShellState, last_input_tick_dw: &mut u32) -> (bool, bool) {
    let now = Local::now();
    let (user_idle_secs, cur_tick) = query_user_input_idle();
    let input_active = cur_tick != *last_input_tick_dw;
    *last_input_tick_dw = cur_tick;
    let dt_changed = state.sync_datetime(now.date_naive(), now.time());
    let (well_changed, pomo_done, eye20_done) = state.wellness.tick_second_events();
    let comp_woke = state.tick_companion_second(
        now.date_naive(),
        now.time(),
        user_idle_secs,
        input_active,
        pomo_done,
        eye20_done,
    );
    (dt_changed || well_changed || comp_woke, comp_woke)
}

fn lparam_xy_dip(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = dpi / 96.0;
    (x / scale, y / scale)
}

fn cursor_screen_dip(dpi: f32) -> (f32, f32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    let scale = dpi / 96.0;
    ((pt.x as f32) / scale, (pt.y as f32) / scale)
}

// [Diubah oleh Gemini - 2026-12-09] Fix bug klik-terhalang di sekitar notch: SetWindowRgn presisi lintas-proses + signed HTTRANSPARENT (-1)
fn nchittest_lresult(inside: bool) -> LRESULT {
    if inside {
        LRESULT(HTCLIENT as isize)
    } else {
        LRESULT(HTTRANSPARENT as isize)
    }
}

fn hit_area_dirty_rect_px(area: &NotchHitArea, scale: f32) -> Option<RECT> {
    let shapes = area.region_shapes();
    if shapes.is_empty() {
        return None;
    }
    let pad = 16.0 * scale;
    let mut left = f32::MAX;
    let mut top = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for (r, _) in shapes {
        left = left.min(r.x * scale - pad);
        top = top.min(r.y * scale - pad);
        right = right.max(r.right() * scale + pad);
        bottom = bottom.max(r.bottom() * scale + pad);
    }
    if right <= left || bottom <= top {
        return None;
    }
    Some(RECT {
        left: left.floor() as i32,
        top: top.floor() as i32,
        right: right.ceil() as i32,
        bottom: bottom.ceil() as i32,
    })
}

fn compute_hit_region_key(area: &NotchHitArea, scale: f32, max_w_px: i32, max_h_px: i32) -> Vec<[i32; 5]> {
    let pad = 2_i32;
    area.region_shapes()
        .into_iter()
        .filter_map(|(r, radius)| {
            let x1 = ((r.x * scale).floor() as i32 - pad).clamp(0, max_w_px);
            let y1 = if r.y <= 0.5 {
                0
            } else {
                ((r.y * scale).floor() as i32 - pad).clamp(0, max_h_px)
            };
            let x2 = ((r.right() * scale).ceil() as i32 + pad).clamp(x1, max_w_px);
            let y2 = ((r.bottom() * scale).ceil() as i32 + pad + 1).clamp(y1, max_h_px);
            if x2 <= x1 || y2 <= y1 {
                return None;
            }
            let r_px = (radius * scale).round() as i32;
            Some([x1, y1, x2, y2, r_px.max(0)])
        })
        .collect()
}

fn apply_hit_region_key(hwnd: HWND, key: &[[i32; 5]]) {
    unsafe {
        if key.is_empty() {
            let empty = CreateRectRgn(0, 0, 0, 0);
            if !empty.is_invalid() && SetWindowRgn(hwnd, Some(empty), false) == 0 {
                let _ = DeleteObject(HGDIOBJ(empty.0));
            }
            return;
        }
        let mut combined: Option<HRGN> = None;
        for &[x1, y1, x2, y2, r] in key {
            let part = if r > 1 {
                let d = r * 2;
                CreateRoundRectRgn(x1, y1, x2 + 1, y2 + 1, d, d)
            } else {
                CreateRectRgn(x1, y1, x2, y2)
            };
            if part.is_invalid() {
                continue;
            }
            if let Some(acc) = combined {
                let _ = CombineRgn(Some(acc), Some(acc), Some(part), RGN_OR);
                let _ = DeleteObject(HGDIOBJ(part.0));
            } else {
                combined = Some(part);
            }
        }
        if let Some(rgn) = combined {
            if SetWindowRgn(hwnd, Some(rgn), false) == 0 {
                let _ = DeleteObject(HGDIOBJ(rgn.0));
            }
        }
    }
}

#[cfg(test)]
fn apply_main_window_hit_region(hwnd: HWND, area: &NotchHitArea, scale: f32) {
    let max_w = (MAIN_CANVAS_W_DIP * scale).round() as i32;
    let max_h = (MAIN_CANVAS_H_DIP * scale).round() as i32;
    let key = compute_hit_region_key(area, scale, max_w, max_h);
    apply_hit_region_key(hwnd, &key);
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCPAINT => return LRESULT(0),
        WM_NCACTIVATE => return LRESULT(1),
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCHITTEST => {
            let inside = with_app(|app| {
                if app.state.drag.is_dragging() {
                    return true;
                }
                let screen_x_px = (lparam.0 & 0xFFFF) as i16 as i32;
                let screen_y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut wr = RECT::default();
                let (lx, ly) = if GetWindowRect(hwnd, &mut wr).is_ok() {
                    let scale = app.scale();
                    (
                        (screen_x_px - wr.left) as f32 / scale,
                        (screen_y_px - wr.top) as f32 / scale,
                    )
                } else {
                    let (sx, sy) = lparam_xy_dip(lparam, app.dpi);
                    let (ox, oy) = app.state.drag.offset_xy();
                    (sx - (app.home_win_x_dip + ox), sy - (app.home_win_y_dip + oy))
                };
                app.last_hit_area
                    .as_ref()
                    .is_some_and(|area| area.contains(lx, ly))
            })
            .unwrap_or(false);
            return nchittest_lresult(inside);
        }
        WM_MOUSEMOVE => {
            let drag_out_paths: Option<Vec<PathBuf>> = with_app(|app| {
                if !app.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    app.tracking_mouse = true;
                }
                if app.state.drag.is_pressing_or_dragging() {
                    let (sx, sy) = cursor_screen_dip(app.dpi);
                    let home = app.home_idle_screen_rect();
                    let work = app.work_area_dip;
                    let was_drag = app.state.drag.is_dragging();
                    let is_drag = app.state.on_idle_pointer_move(sx, sy, home, work);
                    if is_drag {
                        app.cancel_hover_expand_timer();
                        app.sync_window_position();
                        if !was_drag {
                            app.render_main();
                        }
                    }
                    // Tetap tahan selama PendingPress (tremor sentuh <= 8 dip) agar tidak bentrok dengan hover
                    return None;
                }
                let (lx, ly) = lparam_xy_dip(lparam, app.dpi);
                if let Some(cand) = app.pending_shelf_drag {
                    if should_start_shelf_drag_out(cand.start_x, cand.start_y, lx, ly) {
                        app.pending_shelf_drag = None;
                        if let Some(item) = app.state.shelf.items.get(cand.idx) {
                            app.dragging_shelf_out = true;
                            return Some(vec![PathBuf::from(&item.path)]);
                        }
                    }
                    return None;
                }
                if !app.state.expanded {
                    let inside = app
                        .last_hit_area
                        .as_ref()
                        .is_some_and(|area| area.contains(lx, ly));
                    if inside {
                        let woke_bloom = app.state.wake_from_idle_bloom();
                        let woke_peek = app.state.companion.on_hover_peek(app.state.settings.show_idle_blink);
                        let woke_tac = app.state.tactile.set_hovered(true);
                        if woke_bloom || woke_peek || woke_tac {
                            app.wake_animation();
                            app.render_main();
                        }
                        if let Some(delay_ms) = app.state.hover_expand_delay_ms() {
                            app.arm_hover_expand_timer(delay_ms);
                        }
                    } else {
                        app.cancel_hover_expand_timer();
                        if app.state.tactile.set_hovered(false) {
                            app.wake_animation();
                        }
                    }
                } else {
                    app.cancel_hover_close_timer();
                    app.outside_hover_ticks = 0;
                    let hov = app.main_hits.hit_test(lx, ly);
                    if hov != app.state.hovered_action {
                        app.state.hovered_action = hov;
                        if hov.is_some() {
                            app.state.hover_anim_t = 0.15;
                            app.wake_animation();
                        }
                        app.render_main();
                    }
                }
                None
            })
            .flatten();
            if let Some(paths) = drag_out_paths {
                let _ = ReleaseCapture();
                let outcome = start_ole_file_drag_out(&paths);
                with_app(|app| {
                    app.dragging_shelf_out = false;
                    app.outside_hover_ticks = 0;
                    match outcome {
                        Ok(eff) if eff != DROPEFFECT_NONE => {
                            app.state.status_toast =
                                Some("Berkas berhasil diseret keluar dari Rak".to_string());
                        }
                        Err(e) => {
                            app.state.status_toast = Some(format!("Seret berkas gagal: {e}"));
                        }
                        Ok(_) => {}
                    }
                    app.render_main();
                });
            }
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 as u32 & 0xFFFF) == HTCLIENT {
                let use_hand = with_app(|app| {
                    if app.state.expanded {
                        app.state.hovered_action.is_some()
                    } else {
                        true
                    }
                })
                .unwrap_or(false);
                if use_hand {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
            }
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.tracking_mouse = false;
                app.cancel_hover_expand_timer();
                if app.state.tactile.set_hovered(false) {
                    app.wake_animation();
                }
                let had_hover = app.state.hovered_action.take().is_some();
                if app.state.expanded
                    && !app.state.settings.pinned
                    && !app.state.drag.is_dragging()
                    && app.state.inline_input.is_none()
                    && app.state.guard_alert.is_none()
                {
                    // Otomatis tutup walau `click_to_open=true` setelah jeda halus 260 ms di luar panel!
                    app.arm_hover_close_timer();
                }
                if had_hover {
                    app.render_main();
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let need_capture = with_app(|app| {
                app.cancel_hover_expand_timer();
                app.cancel_hover_close_timer();
                app.pending_shelf_drag = None;
                let (lx, ly) = lparam_xy_dip(lparam, app.dpi);
                if app.state.expanded {
                    if let Some(act) = app.main_hits.hit_test(lx, ly) {
                        if let UiAction::ShelfOpen(idx) = act {
                            // Tahan sebentar untuk membedakan klik buka Explorer vs Drag-Out OLE file keluar notch!
                            app.pending_shelf_drag = Some(ShelfDragCandidate {
                                idx,
                                start_x: lx,
                                start_y: ly,
                            });
                            return true;
                        }
                        app.dispatch_action(act);
                    }
                    false
                } else {
                    let (sx, sy) = cursor_screen_dip(app.dpi);
                    app.state.on_idle_pointer_down(sx, sy);
                    app.wake_animation();
                    app.render_main();
                    true
                }
            })
            .unwrap_or(false);
            if need_capture {
                SetCapture(hwnd);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            // Evaluasi pointer_up SEBELUM ReleaseCapture() (dan di luar borrow saat ReleaseCapture),
            // karena ReleaseCapture() memicu WM_CAPTURECHANGED secara sinkron di Win32.
            let (should_release, deferred_open_idx) = with_app(|app| {
                app.cancel_hover_expand_timer();
                if let Some(cand) = app.pending_shelf_drag.take() {
                    return (true, Some(cand.idx));
                }
                let was_pressing = app.state.drag.is_pressing_or_dragging();
                if !app.state.expanded && was_pressing {
                    let _ = app.state.on_idle_pointer_up();
                    if app.state.expanded {
                        let _ = app.state.tick(10);
                    }
                    app.sync_window_position();
                    app.render_main();
                    app.wake_animation();
                    app.sensors.set_expanded(app.state.expanded);
                    app.sync_expanded_watchers();
                    (true, None)
                } else {
                    (was_pressing, None)
                }
            })
            .unwrap_or((false, None));
            if should_release {
                let _ = ReleaseCapture();
            }
            if let Some(idx) = deferred_open_idx {
                with_app(|app| {
                    app.dispatch_action(UiAction::ShelfOpen(idx));
                });
            }
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            with_app(|app| {
                app.pending_shelf_drag = None;
                if app.state.drag.is_pressing_or_dragging() {
                    app.state
                        .drag
                        .cancel_capture(app.state.settings.drag_return_delay_ms);
                    app.wake_animation();
                    app.render_main();
                }
            });
            return LRESULT(0);
        }
        WM_INPUT => {
            if let Some(wheel_delta) =
                read_raw_mouse_wheel_delta(HRAWINPUT(lparam.0 as *mut core::ffi::c_void))
            {
                with_app(|app| {
                    if !app.state.expanded && app.state.drag.can_expand_menu() {
                        let woke_bloom = app.state.wake_from_idle_bloom();
                        let woke_comp = app
                            .state
                            .companion
                            .on_scroll_wheel(wheel_delta, app.state.settings.show_idle_blink);
                        if woke_bloom || woke_comp {
                            app.wake_animation();
                        }
                    }
                });
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            if delta != 0 {
                with_app(|app| {
                    if app.state.expanded {
                        let act = if delta > 0 {
                            UiAction::PrevPage
                        } else {
                            UiAction::NextPage
                        };
                        app.dispatch_action(act);
                    }
                });
            }
            return LRESULT(0);
        }
        WM_APP_SENSOR_UPDATE => {
            with_app(|app| {
                let mut any_changed = false;
                if let Some(lres) = app.sensors.take_lyrics_result() {
                    if app.apply_lyrics_result(lres) {
                        any_changed = true;
                    }
                }
                if let Some(snap) = app.sensors.take_latest() {
                    if app.apply_sensor_snapshot(snap) {
                        any_changed = true;
                    }
                }
                app.sync_living_idle_timer();
                if any_changed {
                    app.render_main();
                    if app.state.floating_lyrics_open {
                        app.sync_pro_windows();
                    }
                    if app.state.settings_open {
                        app.render_settings();
                    }
                    if !app.state.expanded
                        && !app.state.settings_open
                        && !app.state.palette_open
                    {
                        app.trim_idle_memory_throttled();
                    }
                }
            });
            return LRESULT(0);
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut core::ffi::c_void);
            let dropped = extract_paths_from_hdrop(hdrop);
            DragFinish(hdrop);
            if !dropped.is_empty() {
                with_app(|app| {
                    app.handle_dropped_files(&dropped);
                });
            }
            return LRESULT(0);
        }
        WM_APP_VSYNC_TICK | WM_TIMER => {
            if msg == WM_TIMER {
                match wparam.0 {
                    TIMER_CLOCK_ID => {
                        with_app(|app| {
                            let (mut dirty, comp_woke) =
                                sync_clock(&mut app.state, &mut app.last_input_tick_dw);
                            app.flush_companion_chime();
                            if comp_woke {
                                app.wake_animation();
                            }
                            let today_str = Local::now().format("%Y-%m-%d").to_string();
                            if app.state.guard.sync_time(now_ms(), &today_str) {
                                let _ = app.state.guard.save_atomic(&app.guard_path);
                                app.sensors.send(SensorCommand::UpdateGuardConfig {
                                    doc: Box::new(app.state.guard.clone()),
                                    screen_time_enabled: app.state.settings.guard_screen_time_enabled,
                                });
                                app.sensors.send(SensorCommand::SyncGuardHosts);
                                dirty = true;
                            }
                            if app.state.breathing_active {
                                app.state.breathing_phase_sec =
                                    app.state.breathing_phase_sec.wrapping_add(1);
                                dirty = true;
                            }
                            if app.state.voice_memo_recording {
                                app.state.voice_memo_secs =
                                    app.state.voice_memo_secs.saturating_add(1);
                                dirty = true;
                            }
                            // Caps Lock HUD ringkas (0 global keyboard hook, 0% overhead)
                            let caps_now = (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0;
                            if caps_now != app.last_caps_lock {
                                app.last_caps_lock = caps_now;
                                if app.state.settings.caps_lock_hud_enabled {
                                    app.state.caps_lock_on = caps_now;
                                    app.state.caps_lock_hud_ticks = 3;
                                    dirty = true;
                                }
                            } else if app.state.caps_lock_hud_ticks > 0 {
                                app.state.caps_lock_hud_ticks -= 1;
                                dirty = true;
                            }
                            // Rotasi wallpaper prosedural otomatis bila diaktifkan
                            if app.state.settings.wallpaper_auto_rotate_mins > 0 {
                                app.wallpaper_rotate_secs = app.wallpaper_rotate_secs.saturating_add(1);
                                let target_s = u32::from(app.state.settings.wallpaper_auto_rotate_mins) * 60;
                                if app.wallpaper_rotate_secs >= target_s {
                                    app.wallpaper_rotate_secs = 0;
                                    app.state.settings.wallpaper_kind =
                                        app.state.settings.wallpaper_kind.next();
                                    app.save_settings_if_needed(true);
                                    app.sensors.send(SensorCommand::ApplyWallpaper {
                                        kind: app.state.settings.wallpaper_kind,
                                        grain: app.state.settings.wallpaper_grain,
                                    });
                                }
                            }
                            // Auto-retry fetch lirik bila percobaan sebelumnya gagal jaringan (maks 2x, jeda 6 detik)
                            if let Some(retry_at) = app.lyrics_retry_after {
                                if Instant::now() >= retry_at {
                                    app.lyrics_retry_after = None;
                                    app.last_lyrics_req.clear();
                                    app.maybe_request_lyrics(false);
                                }
                            }
                            if dirty {
                                app.render_main();
                                if app.state.standby_open
                                    || !app.state.settings.desktop_widgets.is_empty()
                                    || app.state.settings.topbar_enabled
                                    || app.state.floating_lyrics_open
                                    || app.state.cc_flyout_open
                                {
                                    app.sync_pro_windows();
                                }
                            }
                            app.sync_living_idle_timer();
                        });
                        return LRESULT(0);
                    }
                    TIMER_LIVING_IDLE_ID => {
                        with_app(|app| {
                            let now_t = Instant::now();
                            let dt_ms = now_t
                                .saturating_duration_since(app.last_living_tick)
                                .as_millis()
                                .clamp(16, 250) as u32;
                            app.last_living_tick = now_t;

                            if app.anim_timer_active {
                                app.sync_living_idle_timer();
                                return;
                            }

                            // 1. Jam lirik & progress lokal hemat daya (0 GPU draw sampai baris/detik berubah!)
                            let mut rendered_main = false;
                            if app.state.music_playing && app.state.advance_music_clock(dt_ms) {
                                let should_slide_idle = !app.state.expanded
                                    && app.state.settings.idle_lyrics_enabled
                                    && !app.state.settings.reduced_motion
                                    && !app.state.idle_bloom_active
                                    && app.state.lyric_slide.slide_t < 1.0;
                                if should_slide_idle {
                                    app.wake_animation();
                                } else if !app.state.expanded
                                    || app.state.active_page == NotchPage::Music
                                {
                                    app.render_main();
                                    rendered_main = true;
                                }
                                if app.state.floating_lyrics_open {
                                    app.sync_pro_windows();
                                }
                                if app.anim_timer_active {
                                    return;
                                }
                            }

                            let bloom_vis = !app.state.expanded
                                && app.state.drag.can_expand_menu()
                                && app.state.is_bloom_visual_active();
                            if bloom_vis && !app.state.settings.reduced_motion {
                                // Bangun instan jika user berinteraksi (mouse/keyboard/klik) saat Auto-Idle Bloom aktif
                                if app.state.idle_bloom_active {
                                    let (_, cur_dw) = query_user_input_idle();
                                    if app.bloom_wake_grace_ticks > 0 {
                                        app.bloom_wake_grace_ticks -= 1;
                                        app.last_input_tick_dw = cur_dw;
                                    } else if cur_dw != app.last_input_tick_dw {
                                        app.last_input_tick_dw = cur_dw;
                                        if app.state.wake_from_idle_bloom() {
                                            app.wake_animation();
                                            return;
                                        }
                                    }
                                }
                                let prev_lvl = app.state.bloom_beat_level;
                                let prev_a = app.state.bloom_beat_alpha;
                                let beat_sample = app.sensors.take_live_beat();
                                app.state.step_bloom_pulse(beat_sample, dt_ms);
                                let bloom_changed = (app.state.bloom_beat_level - prev_lvl).abs()
                                    > 0.002
                                    || (app.state.bloom_beat_alpha - prev_a).abs() > 0.002
                                    || app.state.bloom_beat_alpha > 0.004;
                                if bloom_changed {
                                    app.state.companion.tick_living_ambient(
                                        dt_ms,
                                        app.state.settings.reduced_motion,
                                    );
                                    if !rendered_main {
                                        app.render_main();
                                    }
                                }
                                app.sync_living_idle_timer();
                            } else if !app.state.expanded
                                && app.state.drag.can_expand_menu()
                                && !app.state.settings.reduced_motion
                                && app.state.settings.show_idle_blink
                                && !app.state.music_playing
                            {
                                let cursor_moved = app.update_companion_cursor_gaze();
                                let active_motion = cursor_moved
                                    || app.state.companion.needs_active_idle_render()
                                    || app.state.center_eyes.active
                                    || app.state.intro_hello.active
                                    || app.state.periodic_peek.active;
                                if active_motion {
                                    app.state.companion.tick_living_ambient(
                                        dt_ms,
                                        app.state.settings.reduced_motion,
                                    );
                                    if !rendered_main {
                                        app.render_main();
                                    }
                                }
                                app.sync_living_idle_timer();
                            } else {
                                app.sync_living_idle_timer();
                            }
                        });
                        return LRESULT(0);
                    }
                    TIMER_HOVER_EXPAND_ID => {
                        with_app(|app| {
                            app.cancel_hover_expand_timer();
                            if !app.state.expanded
                                && !app.state.drag.is_pressing_or_dragging()
                                && app.cursor_in_main_hit_area()
                            {
                                app.state.on_hover_intent_ready();
                                if app.state.expanded {
                                    let _ = app.state.tick(10);
                                    app.sync_window_position();
                                    app.render_main();
                                    app.wake_animation();
                                    app.sensors.set_expanded(true);
                                    app.sync_expanded_watchers();
                                }
                            }
                        });
                        return LRESULT(0);
                    }
                    TIMER_HOVER_CLOSE_ID => {
                        with_app(|app| {
                            app.cancel_hover_close_timer();
                            let lbtn_down =
                                (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                            if app.state.expanded
                                && !lbtn_down
                                && !app.dragging_shelf_out
                                && !app.cursor_in_main_hit_area()
                            {
                                app.state.on_hover_leave();
                                let _ = app.state.tick(10);
                                app.sync_window_position();
                                app.render_main();
                                app.wake_animation();
                                app.sensors.set_expanded(app.state.expanded);
                                app.sync_expanded_watchers();
                            }
                        });
                        return LRESULT(0);
                    }
                    TIMER_OUTSIDE_CLICK_ID => {
                        let lbtn_down =
                            (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                        let rbtn_down =
                            (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0;
                        with_app(|app| {
                            if !app.state.expanded
                                || app.state.settings.pinned
                                || app.dragging_shelf_out
                            {
                                app.outside_hover_ticks = 0;
                                app.relaunch_open_grace_ticks = 0;
                                return;
                            }
                            if app.cursor_in_main_hit_area() {
                                app.outside_hover_ticks = 0;
                                app.relaunch_open_grace_ticks = 0;
                                return;
                            }
                            if app.relaunch_open_grace_ticks > 0 {
                                app.relaunch_open_grace_ticks =
                                    app.relaunch_open_grace_ticks.saturating_sub(1);
                                // 360 ms awal abaikan sisa tombol klik dari ikon Desktop/Tray yang baru dibuka
                                if app.relaunch_open_grace_ticks >= 39 {
                                    app.outside_hover_ticks = 0;
                                    return;
                                }
                            }
                            // 1. Klik di luar panel -> tutup seketika (kecuali jika sedang seret file ke Notch!)
                            if (lbtn_down || rbtn_down) && !app.state.drop_tray_armed {
                                if !app.cursor_in_secondary_window() {
                                    app.outside_hover_ticks = 0;
                                    app.relaunch_open_grace_ticks = 0;
                                    app.state.on_outside_click();
                                    let _ = app.state.tick(10);
                                    app.sync_window_position();
                                    app.render_main();
                                    app.wake_animation();
                                    app.sensors.set_expanded(app.state.expanded);
                                    app.sync_expanded_watchers();
                                }
                                return;
                            }
                            // 2. Kursor sudah menjauh dari panel tanpa klik -> otomatis tutup ~480 ms (kecuali masih dalam jeda buka dari Desktop/Tray)
                            if !lbtn_down && !rbtn_down && app.relaunch_open_grace_ticks == 0 {
                                app.outside_hover_ticks = app.outside_hover_ticks.saturating_add(1);
                                if app.outside_hover_ticks >= 4 {
                                    app.outside_hover_ticks = 0;
                                    app.state.on_hover_leave();
                                    app.sensors.set_expanded(app.state.expanded);
                                    app.sync_expanded_watchers();
                                    app.sync_window_position();
                                    app.wake_animation();
                                    app.render_main();
                                }
                            }
                        });
                        return LRESULT(0);
                    }
                    _ => {}
                }
            }
            with_app(|app| {
                if !app.anim_timer_active {
                    return;
                }
                let now = Instant::now();
                let dt_ms = now
                    .saturating_duration_since(app.last_tick)
                    .as_millis()
                    .clamp(4, 34) as u32;
                app.last_tick = now;
                let lyrics_vsync_dirty = if app.state.music_playing {
                    app.state.advance_music_clock(dt_ms)
                } else {
                    false
                };
                if !app.state.expanded {
                    if app.state.is_bloom_visual_active() {
                        let beat_sample = app.sensors.take_live_beat();
                        app.state.step_bloom_pulse(beat_sample, dt_ms);
                        app.state
                            .companion
                            .tick_living_ambient(dt_ms, app.state.settings.reduced_motion);
                    } else if app.state.settings.show_idle_blink {
                        app.update_companion_cursor_gaze();
                        app.state
                            .companion
                            .tick_living_ambient(dt_ms, app.state.settings.reduced_motion);
                    }
                }
                let prev_hover_t = app.state.hover_anim_t;
                let moving = app.state.tick(dt_ms);
                app.sync_window_position();
                app.render_main();
                if app.state.settings_open && (app.state.hover_anim_t - prev_hover_t).abs() > 0.001
                {
                    app.render_settings();
                }
                if (app.state.prompter.open && app.state.prompter.playing)
                    || (lyrics_vsync_dirty && app.state.floating_lyrics_open)
                {
                    app.sync_pro_windows();
                }
                if !moving {
                    app.stop_animation_if_idle();
                }
            });
            return LRESULT(0);
        }
        WM_HOTKEY => {
            with_app(|app| match wparam.0 as i32 {
                HK_PALETTE => app.open_palette_window(),
                HK_HIDE_TO_LINE => app.dispatch_action(UiAction::ToggleHideToLine),
                HK_SETTINGS => app.open_settings_window(),
                HK_EMERGENCY_RECOVER => {
                    let _ = restore_user_environment_now();
                    app.sensors.send(SensorCommand::SetHideWindowsBanners(false));
                    app.sensors.send(SensorCommand::SetTaskbarHidden(false));
                    app.state.settings.hide_windows_banners = false;
                    app.state.settings.dock_hide_taskbar = false;
                    app.save_settings_if_needed(true);
                    app.state.status_toast =
                        Some("Pemulihan darurat: Taskbar, Explorer & Notifikasi aktif".to_string());
                    app.render_main();
                }
                _ => {}
            });
            return LRESULT(0);
        }
        WM_APP_TRAY => {
            let ev = lparam.0 as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                with_app(|app| {
                    if app.state.settings.hidden_to_line || app.state.idle_bloom_active || !app.state.expanded {
                        app.activate_from_relaunch(false);
                    } else {
                        app.state.set_expanded(false);
                        app.sensors.set_expanded(false);
                        app.sync_expanded_watchers();
                        app.wake_animation();
                        app.render_main();
                    }
                });
            } else if ev == WM_RBUTTONUP {
                let choice = with_app(|app| {
                    TrayIcon::show_context_menu(
                        hwnd,
                        app.state.settings.language,
                        app.state.settings.hidden_to_line,
                    )
                })
                .flatten();
                if let Some(cmd) = choice {
                    with_app(|app| match cmd {
                        TRAY_CMD_TOGGLE => {
                            if !app.state.expanded || app.state.settings.hidden_to_line {
                                app.activate_from_relaunch(false);
                            } else {
                                app.state.set_expanded(false);
                                app.sensors.set_expanded(false);
                                app.sync_expanded_watchers();
                                app.wake_animation();
                                app.render_main();
                            }
                        }
                        TRAY_CMD_HIDE_LINE => app.dispatch_action(UiAction::ToggleHideToLine),
                        TRAY_CMD_SETTINGS => app.open_settings_window(),
                        TRAY_CMD_QUIT => {
                            let _ = restore_default_banners_now();
                            PostQuitMessage(0);
                        }
                        _ => {}
                    });
                }
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as f32).max(96.0);
            with_app(|app| {
                let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let (work_px, _) = monitor_work_area_and_dpi(mon);
                let geom = compute_main_window_geometry(work_px, new_dpi);
                app.dpi = geom.dpi;
                app.work_area_dip = geom.work_area_dip;
                app.home_win_x_dip = geom.home_win_x_dip;
                app.home_win_y_dip = geom.home_win_y_dip;
                let (ox, oy) = app.state.drag.offset_xy();
                let scale = app.scale();
                let x_px = ((app.home_win_x_dip + ox) * scale).round() as i32;
                let y_px = ((app.home_win_y_dip + oy) * scale).round() as i32;
                app.last_win_pos_px = Some((x_px, y_px));
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    x_px,
                    y_px,
                    geom.win_w_px,
                    geom.win_h_px,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                let _ = app.main_surface.resize(
                    &app.dev,
                    geom.win_w_px as u32,
                    geom.win_h_px as u32,
                    app.dpi,
                );
                app.applied_rgn_key = None;
                app.pro_wins.reposition_for_dpi(app.work_area_dip, app.dpi);
                app.render_main();
                app.sync_pro_windows();
            });
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let ctrl_down = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let handled = with_app(|app| {
                if app.state.inline_input.is_none() {
                    return false;
                }
                if vk == VK_ESCAPE.0 {
                    app.state.inline_input = None;
                    app.render_main();
                    return true;
                }
                if vk == VK_RETURN.0 {
                    app.submit_inline_input();
                    return true;
                }
                if vk == VK_BACK.0 {
                    if let Some(inp) = &mut app.state.inline_input {
                        inp.backspace();
                        app.render_main();
                    }
                    return true;
                }
                if ctrl_down && vk == VK_V.0 {
                    if let Some(clip) = read_clipboard_text_now()
                        .or_else(|| app.state.clipboard.first_text().map(str::to_string))
                    {
                        if let Some(inp) = &mut app.state.inline_input {
                            for ch in clip.chars().take(120) {
                                inp.push_char(ch);
                            }
                            app.render_main();
                        }
                    }
                    return true;
                }
                false
            })
            .unwrap_or(false);
            if handled {
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                let handled = with_app(|app| {
                    if let Some(inp) = &mut app.state.inline_input {
                        if !ch.is_control() {
                            inp.push_char(ch);
                            app.render_main();
                        }
                        return true;
                    }
                    false
                })
                .unwrap_or(false);
                if handled {
                    return LRESULT(0);
                }
            }
        }
        WM_PAINT => {
            with_app(|app| app.render_main());
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_QUERYENDSESSION => {
            return LRESULT(1);
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                let _ = restore_user_environment_now();
                with_app(|app| {
                    app.sensors.send(SensorCommand::SetHideWindowsBanners(false));
                    app.sensors.send(SensorCommand::SetTaskbarHidden(false));
                });
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            let _ = restore_user_environment_now();
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            let _ = restore_default_banners_now();
            let _ = RevokeDragDrop(hwnd);
            PostQuitMessage(0);
            return LRESULT(0);
        }
        other => {
            let handled_custom = with_app(|app| {
                if other != 0 && other == app.msg_activate_existing {
                    app.activate_from_relaunch(wparam.0 != 0);
                    return true;
                }
                if other != 0 && other == app.msg_taskbar_created {
                    app._tray = TrayIcon::add(hwnd);
                    if app.state.settings.dock_enabled && app.state.settings.dock_hide_taskbar {
                        app.sensors.send(SensorCommand::SetTaskbarHidden(true));
                    }
                    return true;
                }
                false
            })
            .unwrap_or(false);
            if handled_custom {
                return LRESULT(0);
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            with_app(|app| {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                let dpi = GetDpiForWindow(hwnd) as f32;
                let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
                let hov = app.settings_hits.hit_test(x, y);
                if hov != app.state.hovered_action {
                    app.state.hovered_action = hov;
                    if hov.is_some() {
                        app.state.hover_anim_t = 0.15;
                        app.wake_animation();
                    }
                    app.render_settings();
                }
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                if app.state.hovered_action.take().is_some() {
                    app.render_settings();
                }
            });
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            if (lparam.0 as u32 & 0xFFFF) == HTCLIENT {
                let use_hand = with_app(|app| app.state.hovered_action.is_some()).unwrap_or(false);
                if use_hand {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
            }
        }
        WM_LBUTTONDOWN => {
            with_app(|app| {
                let dpi = GetDpiForWindow(hwnd) as f32;
                let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
                if let Some(act) = app.settings_hits.hit_test(x, y) {
                    if !matches!(
                        act,
                        UiAction::SettingsFocusGuardAdd | UiAction::SettingsFocusGuardSearch
                    ) {
                        app.state.settings_input_focus = None;
                    }
                    app.dispatch_action(act);
                } else if app.state.settings_input_focus.take().is_some() {
                    app.render_settings();
                }
            });
            return LRESULT(0);
        }
        WM_INPUT => {
            if let Some(wheel_delta) =
                read_raw_mouse_wheel_delta(HRAWINPUT(lparam.0 as *mut core::ffi::c_void))
            {
                with_app(|app| {
                    if !app.state.expanded && app.state.drag.can_expand_menu() {
                        let woke_bloom = app.state.wake_from_idle_bloom();
                        let woke_comp = app
                            .state
                            .companion
                            .on_scroll_wheel(wheel_delta, app.state.settings.show_idle_blink);
                        if woke_bloom || woke_comp {
                            app.wake_animation();
                        }
                    }
                });
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            if delta != 0 {
                let step = if delta > 0 { -1 } else { 1 };
                with_app(|app| {
                    if app.state.settings_tab == 3 {
                        app.dispatch_action(UiAction::GuardListPageDelta(step));
                    } else if app.state.settings_tab == 4 && app.state.settings_utilities_subtab == 1
                    {
                        app.dispatch_action(UiAction::SettingsLauncherPageDelta(step));
                    }
                });
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let ctrl_down = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            with_app(|app| {
                let Some(focus) = app.state.settings_input_focus else {
                    return;
                };
                if vk == VK_ESCAPE.0 {
                    app.state.settings_input_focus = None;
                    app.render_settings();
                } else if vk == VK_BACK.0 {
                    match focus {
                        SettingsInlineFocus::GuardAddDomain => {
                            app.state.settings_guard_input.pop();
                        }
                        SettingsInlineFocus::GuardSearch => {
                            app.state.guard_search_query.pop();
                            app.state.guard_list_page = 0;
                        }
                    }
                    app.render_settings();
                } else if vk == VK_RETURN.0 && focus == SettingsInlineFocus::GuardAddDomain {
                    app.dispatch_action(UiAction::SettingsSubmitGuardAdd);
                } else if ctrl_down && vk == VK_V.0 {
                    if let Some(clip) = read_clipboard_text_now()
                        .or_else(|| app.state.clipboard.first_text().map(str::to_string))
                    {
                        let target = match focus {
                            SettingsInlineFocus::GuardAddDomain => &mut app.state.settings_guard_input,
                            SettingsInlineFocus::GuardSearch => {
                                app.state.guard_list_page = 0;
                                &mut app.state.guard_search_query
                            }
                        };
                        for ch in clip.chars().take(80) {
                            if !ch.is_control() && target.chars().count() < 120 {
                                target.push(ch);
                            }
                        }
                        app.render_settings();
                    }
                }
            });
            return LRESULT(0);
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    with_app(|app| {
                        if let Some(focus) = app.state.settings_input_focus {
                            match focus {
                                SettingsInlineFocus::GuardAddDomain => {
                                    if app.state.settings_guard_input.chars().count() < 120 {
                                        app.state.settings_guard_input.push(ch);
                                    }
                                }
                                SettingsInlineFocus::GuardSearch => {
                                    if app.state.guard_search_query.chars().count() < 80 {
                                        app.state.guard_search_query.push(ch);
                                        app.state.guard_list_page = 0;
                                    }
                                }
                            }
                            app.render_settings();
                        }
                    });
                }
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as f32).max(96.0);
            let suggested = lparam.0 as *const RECT;
            if !suggested.is_null() {
                let r = *suggested;
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            with_app(|app| {
                let mut client = RECT::default();
                let (cw, ch) = if GetClientRect(hwnd, &mut client).is_ok()
                    && client.right > client.left
                    && client.bottom > client.top
                {
                    (
                        (client.right - client.left) as u32,
                        (client.bottom - client.top) as u32,
                    )
                } else {
                    let s = new_dpi / 96.0;
                    (
                        (SETTINGS_W_DIP * s).round() as u32,
                        (SETTINGS_H_DIP * s).round() as u32,
                    )
                };
                if let Some(surface) = &mut app.settings_surface {
                    let _ = surface.resize(&app.dev, cw, ch, new_dpi);
                }
                app.render_settings();
            });
            return LRESULT(0);
        }
        WM_PAINT => {
            with_app(|app| app.render_settings());
        }
        WM_CLOSE => {
            with_app(|app| {
                app.state.settings_open = false;
                app.settings_surface = None;
                app.settings_hwnd = None;
                if !app.state.expanded && !app.state.palette_open {
                    app.trim_idle_memory();
                }
            });
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn palette_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            with_app(|app| {
                let dpi = GetDpiForWindow(hwnd) as f32;
                let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
                let hov = app.palette_hits.hit_test(x, y);
                if hov != app.state.hovered_action {
                    app.state.hovered_action = hov;
                    app.render_palette();
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            with_app(|app| {
                let dpi = GetDpiForWindow(hwnd) as f32;
                let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
                if let Some(act) = app.palette_hits.hit_test(x, y) {
                    app.close_palette_window();
                    app.dispatch_action(act);
                }
            });
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            with_app(|app| match wparam.0 as u16 {
                x if x == VK_ESCAPE.0 => app.close_palette_window(),
                x if x == VK_BACK.0 => {
                    app.state.palette_query.pop();
                    app.state.palette_selected = 0;
                    app.render_palette();
                }
                x if x == VK_UP.0 => {
                    app.state.palette_selected = app.state.palette_selected.saturating_sub(1);
                    app.render_palette();
                }
                x if x == VK_DOWN.0 => {
                    let count = app.state.palette_commands().len();
                    if count > 0 {
                        app.state.palette_selected = (app.state.palette_selected + 1).min(count - 1);
                    }
                    app.render_palette();
                }
                x if x == VK_RETURN.0 => {
                    let cmds = app.state.palette_commands();
                    if let Some(cmd) = cmds.get(app.state.palette_selected) {
                        let act = cmd.action;
                        app.close_palette_window();
                        app.dispatch_action(act);
                    }
                }
                _ => {}
            });
            return LRESULT(0);
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    with_app(|app| {
                        app.state.palette_query.push(ch);
                        app.state.palette_selected = 0;
                        app.render_palette();
                    });
                }
            }
            return LRESULT(0);
        }
        WM_KILLFOCUS => {
            with_app(|app| app.close_palette_window());
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as f32).max(96.0);
            let s = new_dpi / 96.0;
            let w_px = (PALETTE_W_DIP * s).round() as i32;
            let h_px = (PALETTE_H_DIP * s).round() as i32;
            let _ = SetWindowPos(hwnd, None, 0, 0, w_px, h_px, SWP_NOACTIVATE | SWP_NOZORDER | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE);
            with_app(|app| {
                if let Some(surface) = &mut app.palette_surface {
                    let _ = surface.resize(&app.dev, w_px as u32, h_px as u32, new_dpi);
                }
                app.render_palette();
            });
            return LRESULT(0);
        }
        WM_PAINT => {
            with_app(|app| app.render_palette());
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn dock_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(res) = ProWindows::handle_common_nc(msg) {
        return res;
    }
    let (is_click, is_move, is_paint) = ProWindows::is_click_or_move(msg);
    if is_move {
        with_app(|app| {
            app.pro_wins.track_dock_leave(hwnd);
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            let hovered_item = match app.pro_wins.hit_test_hwnd(hwnd, x, y) {
                Some(UiAction::DockActivateItem(idx)) => app
                    .state
                    .dock_items
                    .get(idx)
                    .filter(|it| it.running && it.hwnd != 0)
                    .map(|_| idx),
                _ => None,
            };
            let hover_moved = app.state.dock_hover_x.is_none_or(|prev| (prev - x).abs() > 2.0);
            let prev_changed = hovered_item != app.state.dock_preview_item;
            if hover_moved || prev_changed {
                app.state.dock_hover_x = Some(x);
                app.state.dock_preview_item = hovered_item;
                app.sync_pro_windows();
            }
        });
        return LRESULT(0);
    }
    if ProWindows::is_mouse_leave(msg) {
        with_app(|app| {
            app.pro_wins.dock_tracking = false;
            let mut changed = app.state.dock_hover_x.take().is_some();
            // Pertahankan DWM Live Preview bila kursor naik ke jendela preview itu sendiri
            let mut pt = POINT::default();
            let in_preview = GetCursorPos(&mut pt).is_ok()
                && app.pro_wins.dock_preview.as_ref().is_some_and(|p| {
                    let mut r = RECT::default();
                    GetWindowRect(p.slot.hwnd, &mut r).is_ok()
                        && pt.x >= r.left
                        && pt.x <= r.right
                        && pt.y >= r.top
                        && pt.y <= r.bottom
                });
            if !in_preview && app.state.dock_preview_item.take().is_some() {
                changed = true;
            }
            if changed {
                app.sync_pro_windows();
            }
        });
        return LRESULT(0);
    }
    if ProWindows::is_right_click(msg) {
        let choice = with_app(|app| {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            if let Some(UiAction::DockActivateItem(idx)) = app.pro_wins.hit_test_hwnd(hwnd, x, y) {
                if let Some(item) = app.state.dock_items.get(idx) {
                    return ProWindows::show_dock_context_menu(
                        hwnd,
                        idx,
                        item.pinned,
                        item.running && item.hwnd != 0,
                    );
                }
            }
            None
        })
        .flatten();
        if let Some(act) = choice {
            with_app(|app| {
                if matches!(act, UiAction::OpenSettings) {
                    app.state.settings_tab = 5;
                }
                app.dispatch_action(act);
            });
        }
        return LRESULT(0);
    }
    if is_click {
        with_app(|app| {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            if let Some(act) = app.pro_wins.hit_test_hwnd(hwnd, x, y) {
                app.dispatch_action(act);
            }
        });
        return LRESULT(0);
    }
    if is_paint {
        with_app(|app| app.sync_pro_windows());
    }
    ProWindows::def_proc(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn pro_aux_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(res) = ProWindows::handle_common_nc(msg) {
        return res;
    }
    if ProWindows::is_escape_key(msg, wparam) {
        with_app(|app| {
            if app.state.standby_open {
                app.dispatch_action(UiAction::ToggleStandby);
            } else if app.state.cc_flyout_open {
                app.dispatch_action(UiAction::ToggleControlCenterFlyout);
            } else if app.state.dock_stack_open.is_some() {
                app.dispatch_action(UiAction::DockCloseStack);
            }
        });
        return LRESULT(0);
    }
    if ProWindows::is_mouse_leave(msg) {
        with_app(|app| {
            if app.pro_wins.dock_preview.as_ref().is_some_and(|p| p.slot.hwnd == hwnd)
                && app.state.dock_preview_item.take().is_some()
            {
                app.sync_pro_windows();
            }
        });
        return LRESULT(0);
    }
    let (is_click, is_move, is_paint) = ProWindows::is_click_or_move(msg);
    if is_click {
        let mut started_drag = false;
        with_app(|app| {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            if let Some(act) = app.pro_wins.hit_test_hwnd(hwnd, x, y) {
                app.dispatch_action(act);
            } else {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok()
                    && app.pro_wins.try_begin_drag_overlay(hwnd, pt.x, pt.y)
                {
                    started_drag = true;
                }
            }
        });
        if started_drag {
            SetCapture(hwnd);
        }
        return LRESULT(0);
    }
    if is_move {
        with_app(|app| {
            if app.pro_wins.dock_preview.as_ref().is_some_and(|p| p.slot.hwnd == hwnd) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }
            if app.pro_wins.dragging_overlay.is_some() {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    app.pro_wins.move_dragged_overlay(pt.x, pt.y);
                }
            }
        });
        return LRESULT(0);
    }
    if msg == WM_LBUTTONUP {
        let mut ended = false;
        with_app(|app| {
            if let Some((widget_id, sx, sy)) =
                app.pro_wins.end_drag_overlay(app.work_area_dip, app.dpi)
            {
                if let Some(wid) = widget_id {
                    if let Some(inst) = app
                        .state
                        .settings
                        .desktop_widgets
                        .iter_mut()
                        .find(|w| w.id == wid)
                    {
                        inst.x_dip = sx;
                        inst.y_dip = sy;
                    }
                } else {
                    app.state.settings.sticky_pos_x = Some(sx);
                    app.state.settings.sticky_pos_y = Some(sy);
                }
                app.save_settings_if_needed(true);
                ended = true;
            }
        });
        if ended {
            let _ = ReleaseCapture();
        }
        return LRESULT(0);
    }
    if is_paint {
        with_app(|app| app.sync_pro_windows());
    }
    ProWindows::def_proc(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn launchpad_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(res) = ProWindows::handle_common_nc(msg) {
        return res;
    }
    match msg {
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                with_app(|app| app.dispatch_action(UiAction::ToggleLaunchpad));
                return LRESULT(0);
            }
            if vk == VK_BACK.0 {
                with_app(|app| {
                    app.state.launchpad_query.pop();
                    app.state.launchpad_selected = 0;
                    app.sync_pro_windows();
                });
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 {
                with_app(|app| {
                    let idxs = app.state.filtered_launchpad_indices();
                    if let Some(&app_idx) = idxs.get(app.state.launchpad_selected) {
                        app.dispatch_action(UiAction::LaunchpadActivate(app_idx));
                    }
                });
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    with_app(|app| {
                        if app.state.launchpad_query.chars().count() < 48 {
                            app.state.launchpad_query.push(ch);
                            app.state.launchpad_selected = 0;
                            app.sync_pro_windows();
                        }
                    });
                    return LRESULT(0);
                }
            }
        }
        WM_LBUTTONDOWN => {
            with_app(|app| {
                let dpi = GetDpiForWindow(hwnd) as f32;
                let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
                if let Some(act) = app.pro_wins.hit_test_hwnd(hwnd, x, y) {
                    app.dispatch_action(act);
                } else {
                    app.dispatch_action(UiAction::ToggleLaunchpad);
                }
            });
            return LRESULT(0);
        }
        WM_PAINT => {
            with_app(|app| app.sync_pro_windows());
        }
        _ => {}
    }
    ProWindows::def_proc(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn snip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(res) = ProWindows::handle_common_nc(msg) {
        return res;
    }
    match msg {
        WM_KEYDOWN if (wparam.0 as u16) == VK_ESCAPE.0 => {
            with_app(|app| app.pro_wins.close_snip());
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            with_app(|app| app.pro_wins.close_snip());
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            with_app(|app| {
                if let Some(s) = &mut app.pro_wins.snip {
                    s.drag_start = Some((x, y));
                    s.drag_cur = Some((x, y));
                }
                app.pro_wins.render_snip(&app.dev, &app.state);
            });
            SetCapture(hwnd);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            with_app(|app| {
                if let Some(s) = &mut app.pro_wins.snip {
                    if s.drag_start.is_some() {
                        s.drag_cur = Some((x, y));
                        app.pro_wins.render_snip(&app.dev, &app.state);
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            with_app(|app| {
                if let Some(s) = app.pro_wins.snip.take() {
                    let _ = ShowWindow(s.slot.hwnd, SW_HIDE);
                    let _ = DestroyWindow(s.slot.hwnd);
                    if let (Some((x0, y0)), Some((x1, y1))) = (s.drag_start, s.drag_cur) {
                        let rx = (x0.min(x1) * s.scale).round().max(0.0) as u32;
                        let ry = (y0.min(y1) * s.scale).round().max(0.0) as u32;
                        let rw = ((x1 - x0).abs() * s.scale).round() as u32;
                        let rh = ((y1 - y0).abs() * s.scale).round() as u32;
                        if rw >= 8 && rh >= 8 {
                            app.sensors.send(SensorCommand::CropSnipOcr {
                                screen_w: s.screen_w,
                                screen_h: s.screen_h,
                                screen_bgra: s.screen_bgra,
                                x: rx,
                                y: ry,
                                w: rw,
                                h: rh,
                            });
                            app.state.status_toast =
                                Some("Memproses potongan layar + WinRT OCR...".to_string());
                        }
                    }
                    app.render_main();
                }
            });
            return LRESULT(0);
        }
        WM_PAINT => {
            with_app(|app| app.pro_wins.render_snip(&app.dev, &app.state));
        }
        _ => {}
    }
    ProWindows::def_proc(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn colorpick_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(res) = ProWindows::handle_common_nc(msg) {
        return res;
    }
    match msg {
        WM_KEYDOWN if (wparam.0 as u16) == VK_ESCAPE.0 => {
            with_app(|app| app.pro_wins.close_color_picker());
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            with_app(|app| app.pro_wins.close_color_picker());
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let dpi = GetDpiForWindow(hwnd) as f32;
            let (x, y) = lparam_xy_dip(lparam, dpi.max(96.0));
            with_app(|app| {
                if let Some(cp) = &mut app.pro_wins.colorpick {
                    cp.cursor_x_dip = x;
                    cp.cursor_y_dip = y;
                }
                app.pro_wins.render_color_picker(&app.dev, &app.state);
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            with_app(|app| {
                if let Some(cp) = app.pro_wins.colorpick.take() {
                    let _ = ShowWindow(cp.slot.hwnd, SW_HIDE);
                    let _ = DestroyWindow(cp.slot.hwnd);
                    app.state.record_picked_color(&cp.last_hex);
                    app.state.last_picked_rgb = cp.last_rgb;
                    app.sensors.send(SensorCommand::CopyClipboard(cp.last_hex.clone()));
                    app.state.status_toast = Some(format!("Warna {} disalin ke clipboard", cp.last_hex));
                    app.render_main();
                }
            });
            return LRESULT(0);
        }
        WM_PAINT => {
            with_app(|app| app.pro_wins.render_color_picker(&app.dev, &app.state));
        }
        _ => {}
    }
    ProWindows::def_proc(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::interaction::ReleaseOutcome;
    use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;

    #[test]
    fn primary_work_area_dpi_matches_real_monitor_dpi() {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let mon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        let expected_dpi = unsafe {
            if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok()
                && dpi_x >= 96
            {
                dpi_x as f32
            } else {
                (GetDpiForSystem().max(96)) as f32
            }
        };

        let (work_px, reported_dpi) = primary_work_area_and_dpi();
        assert!(
            work_px.right > work_px.left && work_px.bottom > work_px.top,
            "work area harus valid"
        );
        assert!(
            (reported_dpi - expected_dpi).abs() < 0.5,
            "primary_work_area_and_dpi mengembalikan {reported_dpi}, seharusnya {expected_dpi} sesuai monitor aktif"
        );
    }

    #[test]
    fn hidpi_150_main_window_centers_and_scales_physically() {
        let work_px = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let geom = compute_main_window_geometry(work_px, 144.0);
        assert!((geom.work_area_dip.w - 1280.0).abs() < 0.01);
        assert!((geom.work_area_dip.h - 688.0).abs() < 0.01);
        assert_eq!(geom.win_w_px, 1260);
        assert_eq!(geom.win_h_px, 465);
        assert_eq!(geom.win_x_px, 330);
        assert_eq!(geom.win_y_px, 0);
        // Pastikan jendela benar-benar simetris di tengah layar 1920 px
        assert_eq!(geom.win_x_px + geom.win_w_px + geom.win_x_px, 1920);
    }

    #[test]
    fn settings_window_rect_expands_outer_bounds_for_titlebar_at_144_dpi() {
        let work_dip = RectF::new(0.0, 0.0, 1280.0, 688.0);
        let r = compute_settings_window_rect(work_dip, 144.0);
        assert_eq!(r.client_w_px, 1200);
        assert_eq!(r.client_h_px, 810);
        assert!(
            r.outer_w_px > r.client_w_px as i32,
            "outer width ({}) harus memperhitungkan border window (> {})",
            r.outer_w_px,
            r.client_w_px
        );
        assert!(
            r.outer_h_px > r.client_h_px as i32,
            "outer height ({}) harus memperhitungkan titlebar (> {})",
            r.outer_h_px,
            r.client_h_px
        );
        assert!(r.outer_x_px >= 0 && r.outer_y_px >= 0);
    }

    #[test]
    fn titlebar_dark_mode_follows_theme_mode() {
        assert_eq!(titlebar_dark_mode_value(ThemeMode::Dark), 1);
        assert_eq!(titlebar_dark_mode_value(ThemeMode::Light), 0);
    }

    #[test]
    fn win32_lbutton_up_evaluates_before_synchronous_capture_changed() {
        let mut st = ShellState::new(Settings {
            click_to_open: false,
            drag_aside_enabled: true,
            ..Settings::default()
        });
        st.on_idle_pointer_down(960.0, 22.0);
        // Urutan Win32 baru: evaluasi pointer_up DULU, baru ReleaseCapture memicu WM_CAPTURECHANGED
        let outcome = st.on_idle_pointer_up();
        assert_eq!(outcome, ReleaseOutcome::CleanClick);
        assert!(st.expanded);
        // Simulasi WM_CAPTURECHANGED sinkron sesudahnya: tidak boleh merusak state expanded
        if st.drag.is_pressing_or_dragging() {
            st.drag.cancel_capture(st.settings.drag_return_delay_ms);
        }
        assert!(st.expanded, "WM_CAPTURECHANGED after clean click must preserve expanded state");

        // Kasus 2: drag nyata > 8 dip tetap masuk Holding dan TIDAK membuka menu
        let mut st2 = ShellState::new(Settings::default());
        let home = RectF::new(864.0, 6.0, 192.0, 34.0);
        let work = RectF::new(0.0, 0.0, 1920.0, 1040.0);
        st2.on_idle_pointer_down(960.0, 22.0);
        assert!(st2.on_idle_pointer_move(1040.0, 70.0, home, work));
        assert_eq!(st2.on_idle_pointer_up(), ReleaseOutcome::DragReleased);
        assert!(!st2.expanded);
        if st2.drag.is_pressing_or_dragging() {
            st2.drag.cancel_capture(st2.settings.drag_return_delay_ms);
        }
        assert!(!st2.expanded);
        assert!(st2.drag.hold_progress().is_some());
    }

    #[test]
    fn nchittest_outside_returns_signed_httransparent_minus_one() {
        assert_eq!(nchittest_lresult(true), LRESULT(HTCLIENT as isize));
        assert_eq!(
            nchittest_lresult(false),
            LRESULT(-1),
            "WM_NCHITTEST outside hit area must return signed HTTRANSPARENT (-1), not 0xFFFFFFFF"
        );
    }

    static WIN_PROBE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn area_around_idle_notch_is_click_through_to_other_windows() {
        let _guard = WIN_PROBE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use lumen_render::scenes::notch_idle::IdleRenderBounds;
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        unsafe extern "system" fn probe_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        let hinst = unsafe { GetModuleHandleW(None).expect("hinstance") };
        let cls_name = w!("LumenHitTestProbeV3");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(probe_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls_name,
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let geom = compute_main_window_geometry(
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1032,
            },
            96.0,
        );
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls_name,
                w!("Probe"),
                WS_POPUP,
                geom.win_x_px,
                geom.win_y_px,
                geom.win_w_px,
                geom.win_h_px,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .expect("create probe window")
        };
        let idle_geo = solve_idle_geometry(MAIN_CANVAS_W_DIP, &Settings::default(), false, 0.0);
        let hit_area = NotchHitArea::Idle(IdleRenderBounds {
            primary: idle_geo.primary,
            secondary: idle_geo.secondary,
            extra: None,
            corner_radius: idle_geo.corner_radius,
            concave_ear_radius: idle_geo.concave_ear_radius,
            is_anchored: true,
            bloom_pad: 0.0,
        });
        apply_main_window_hit_region(hwnd, &hit_area, 1.0);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        // 1. Di dalam kapsul notch tengah: HARUS mengenai jendela notch
        let inside_pt = POINT {
            x: geom.win_x_px + (idle_geo.primary.center_x().round() as i32),
            y: geom.win_y_px + (idle_geo.primary.center_y().round() as i32),
        };
        let hit_inside = unsafe { WindowFromPoint(inside_pt) };

        // 2. Di sebelah kiri kapsul notch (masih di dalam kotak 840x310, lokasi tab browser!):
        //    HARUS TIDAK mengenai jendela notch (klik-tembus ke layar/app di bawahnya!)
        let left_outside_pt = POINT {
            x: geom.win_x_px + 60,
            y: geom.win_y_px + 20,
        };
        let hit_left = unsafe { WindowFromPoint(left_outside_pt) };

        // 3. Di bawah kapsul notch (masih di dalam kotak 840x310, y=180):
        //    HARUS TIDAK mengenai jendela notch!
        let below_outside_pt = POINT {
            x: geom.win_x_px + (MAIN_CANVAS_W_DIP as i32) / 2,
            y: geom.win_y_px + 180,
        };
        let hit_below = unsafe { WindowFromPoint(below_outside_pt) };

        unsafe {
            let _ = DestroyWindow(hwnd);
        }

        assert_eq!(hit_inside, hwnd, "Titik tepat di kapsul notch harus tetap bisa diklik");
        assert_ne!(
            hit_left, hwnd,
            "BUG TERBUKTI: area sebelah kiri notch (di dalam 840x310) menghalangi klik ke layar/browser!"
        );
        assert_ne!(
            hit_below, hwnd,
            "BUG TERBUKTI: area di bawah notch (di dalam 840x310) menghalangi klik ke layar/browser!"
        );
    }

    #[test]
    fn area_around_expanded_notch_is_click_through_to_other_windows() {
        let _guard = WIN_PROBE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use lumen_core::layout::solve_expanded_geometry;
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        unsafe extern "system" fn probe_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        let hinst = unsafe { GetModuleHandleW(None).expect("hinstance") };
        let cls_name = w!("LumenExpandedHitProbeV3");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(probe_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls_name,
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
        let geom = compute_main_window_geometry(
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1032,
            },
            96.0,
        );
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls_name,
                w!("ProbeExp"),
                WS_POPUP,
                geom.win_x_px,
                geom.win_y_px,
                geom.win_w_px,
                geom.win_h_px,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .expect("create expanded probe window")
        };
        let exp = solve_expanded_geometry(MAIN_CANVAS_W_DIP, &Settings::default());
        let hit_area = NotchHitArea::Expanded {
            shell: exp.shell,
            corner_radius: exp.corner_radius,
        };
        apply_main_window_hit_region(hwnd, &hit_area, 1.0);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        let inside_pt = POINT {
            x: geom.win_x_px + (exp.shell.center_x().round() as i32),
            y: geom.win_y_px + (exp.shell.center_y().round() as i32),
        };
        let left_outside_pt = POINT {
            x: geom.win_x_px + 20,
            y: geom.win_y_px + 80,
        };
        let bottom_outside_pt = POINT {
            x: geom.win_x_px + (MAIN_CANVAS_W_DIP as i32) / 2,
            y: geom.win_y_px + 280,
        };
        let hit_inside = unsafe { WindowFromPoint(inside_pt) };
        let hit_left = unsafe { WindowFromPoint(left_outside_pt) };
        let hit_bottom = unsafe { WindowFromPoint(bottom_outside_pt) };
        unsafe {
            let _ = DestroyWindow(hwnd);
        }

        assert_eq!(hit_inside, hwnd, "Panel terbuka di dalam kontur harus tetap interaktif");
        assert_ne!(hit_left, hwnd, "Area di kiri panel terbuka harus klik-tembus");
        assert_ne!(hit_bottom, hwnd, "Area di bawah panel terbuka harus klik-tembus");
    }

    #[test]
    fn reentrant_with_app_call_does_not_panic() {
        let cell = RefCell::new(Some(42_u32));
        let outer = with_cell_mut(&cell, |v| {
            // Simulasi Win32 mengirim WM_PAINT/WM_ACTIVATE secara sinkron ke wnd_proc saat borrow aktif
            let nested = with_cell_mut(&cell, |inner| *inner + 1);
            assert_eq!(nested, None, "Panggilan re-entrant harus mengembalikan None tanpa panic");
            *v + 1
        });
        assert_eq!(outer, Some(43));
    }

    #[test]
    fn ole_drop_guard_requires_file_hdrop_and_anchored_state() {
        // Klik / seret teks atau tab browser (bukan CF_HDROP) TIDAK boleh membuka Drop Tray
        assert!(!should_arm_ole_drop_tray(false, true, false));
        // Notch sedang digeser (Holding/Returning -> can_expand_menu=false) TIDAK boleh membuka Drop Tray
        assert!(!should_arm_ole_drop_tray(false, false, true));
        // Sudah terbuka -> tidak perlu arm ulang
        assert!(!should_arm_ole_drop_tray(true, true, true));
        // Hanya file CF_HDROP nyata saat Anchored & idle
        assert!(should_arm_ole_drop_tray(false, true, true));
    }

    #[test]
    fn should_start_shelf_drag_out_respects_threshold() {
        assert!(!should_start_shelf_drag_out(100.0, 50.0, 102.0, 52.0));
        assert!(should_start_shelf_drag_out(100.0, 50.0, 106.5, 50.0));
        assert!(should_start_shelf_drag_out(100.0, 50.0, 104.0, 55.0));
    }

    #[test]
    fn shell_file_data_object_roundtrips_temp_file_paths_for_ole_drag_out() {
        let _ole = OleGuard::init();
        let dir = std::env::temp_dir().join("lumen_ole_drag_test");
        let _ = std::fs::create_dir_all(&dir);
        let f1 = dir.join("contoh satu.txt");
        let f2 = dir.join("laporan_final.pdf");
        std::fs::write(&f1, b"hello").expect("tulis f1");
        std::fs::write(&f2, b"%PDF").expect("tulis f2");

        let data_obj =
            create_shell_file_data_object(&[f1.clone(), f2.clone()]).expect("IDataObject Shell");
        assert!(
            data_object_has_hdrop(&data_obj),
            "IDataObject hasil Drag-Out wajib menyediakan format CF_HDROP"
        );
        let extracted = extract_paths_from_data_object(&data_obj);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(extracted.len(), 2);
        assert!(extracted
            .iter()
            .any(|p| p.file_name() == f1.file_name()));
        assert!(extracted
            .iter()
            .any(|p| p.file_name() == f2.file_name()));
    }

    #[test]
    fn relaunch_activation_unhides_wakes_bloom_and_expands_notch() {
        let mut st = ShellState::new(Settings {
            hidden_to_line: true,
            ..Settings::default()
        });
        st.idle_bloom_active = true;
        st.expanded = false;
        let dirty = apply_relaunch_activation(&mut st);
        assert!(dirty, "hidden_to_line=true harus dipulihkan menjadi false");
        assert!(!st.settings.hidden_to_line);
        assert!(!st.idle_bloom_active);
        assert!(st.expanded, "Relaunch shortcut harus langsung memekarkan panel Notch");
    }

    #[test]
    fn dragged_aside_old_position_is_click_through_to_browser_tabs() {
        let _guard = WIN_PROBE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use lumen_core::settings::NotchShape;
        use lumen_render::scenes::notch_idle::IdleRenderBounds;
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        unsafe extern "system" fn probe_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        let hinst = unsafe { GetModuleHandleW(None).expect("hinstance") };
        let cls_name = w!("LumenDraggedProbeV3");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(probe_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls_name,
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
        let geom = compute_main_window_geometry(
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1032,
            },
            96.0,
        );
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls_name,
                w!("ProbeDrag"),
                WS_POPUP,
                geom.win_x_px,
                geom.win_y_px,
                geom.win_w_px,
                geom.win_h_px,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .expect("create dragged probe window")
        };
        let cfg = Settings {
            shape: NotchShape::ThinNotch,
            ..Settings::default()
        };
        let idle_geo = solve_idle_geometry(MAIN_CANVAS_W_DIP, &cfg, false, 0.0);
        let hit_area = NotchHitArea::Idle(IdleRenderBounds {
            primary: idle_geo.primary,
            secondary: idle_geo.secondary,
            extra: None,
            corner_radius: idle_geo.corner_radius,
            concave_ear_radius: idle_geo.concave_ear_radius,
            is_anchored: false,
            bloom_pad: 0.0,
        });
        apply_main_window_hit_region(hwnd, &hit_area, 1.0);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        // Geser jendela notch sejauh (+260, +30) px (simulasi Drag-Aside Holding)
        let ox = 260;
        let oy = 30;
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                geom.win_x_px + ox,
                geom.win_y_px + oy,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE,
            );
        }

        // 1. Titik di BEKAS posisi notch (area tab browser di tengah atas!) HARUS klik-tembus (bukan hwnd)
        let old_notch_center = POINT {
            x: geom.win_x_px + (idle_geo.primary.center_x().round() as i32),
            y: geom.win_y_px + (idle_geo.primary.center_y().round() as i32),
        };
        let hit_old = unsafe { WindowFromPoint(old_notch_center) };

        // 2. Titik di posisi BARU body notch (sudah digeser) tetap mengenai hwnd
        let new_notch_center = POINT {
            x: geom.win_x_px + ox + (idle_geo.primary.center_x().round() as i32),
            y: geom.win_y_px + oy + (idle_geo.primary.center_y().round() as i32),
        };
        let hit_new = unsafe { WindowFromPoint(new_notch_center) };

        unsafe {
            let _ = DestroyWindow(hwnd);
        }

        assert_ne!(
            hit_old, hwnd,
            "Bekas area notch setelah digeser HARUS 100% klik-tembus ke tab browser di belakangnya!"
        );
        assert_eq!(
            hit_new, hwnd,
            "Body notch di posisi hasil geseran harus tetap interaktif"
        );
    }
}
