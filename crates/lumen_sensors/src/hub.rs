// [Diubah oleh Gemini - 2026-12-13] Sub-detik clipboard monitor (teks + CF_HDROP anti-miss), Copy File, ReadClipboardToShelf, & hasil ZIP/Konversi masuk Rak otomatis

use crate::audio_synth::SoundEngine;
use crate::audio_win::{sample_audio_sessions, toggle_mute_pid, MasterPeakMeter};
use crate::banner_win::BannerSuppressor;
use crate::beat_win::BeatLoopback;
use crate::clipboard_win::{
    copy_files_to_clipboard, copy_text_to_clipboard, extract_existing_paths_from_text,
    ClipboardContent, ClipboardMonitor,
};
use crate::desktop_pro_win::{
    detect_whatsapp_incoming_call, empty_recycle_bin, enumerate_dock_items,
    get_active_foreground_app, get_foreground_window_menus, get_master_volume_pct,
    list_recent_downloads, load_latest_user_photo_bgra, query_recycle_bin,
    read_browser_profile_badges, scan_start_menu_apps, set_display_projection,
    set_master_volume_pct, set_monitor_brightness, step_master_volume, TaskbarGuard,
};
use crate::downloads_win::scan_user_downloads;
use crate::file_tools_win::{compress_paths_to_zip, convert_shelf_file};
use crate::guard_win::{
    trigger_install_guard_helper, trigger_sync_hosts_via_task, GuardRuntimeMonitor,
};
use crate::lan_transfer::LanTransferServer;
use crate::media_win::MediaMonitor;
use crate::net_win::{
    ask_gemini_byok_mode, fetch_lyrics_lrclib_smart, fetch_rates_frankfurter,
    fetch_weather_open_meteo, has_saved_ai_key, save_ai_key_dpapi,
};
use crate::notifications_win::WindowsNotificationMonitor;
use crate::privacy_win::read_privacy_status;
use crate::snip_ocr_win::{
    capture_screen_and_ocr, crop_save_and_ocr_region, generate_and_apply_wallpaper,
    sample_cursor_pixel_hex,
};
use crate::system_win::SystemMetricsMonitor;
use crate::tokens_win::scan_ai_tokens_today;
use crate::voice_memo_win::VoiceMemoRecorder;
use crate::{LyricsFetchResult, SensorCommand, SensorSnapshot, WM_APP_SENSOR_UPDATE};
use chrono::Local;
use lumen_core::bloom::MediaBeatSample;
use lumen_core::guard::{now_ms, GuardDoc};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

struct SharedBeatState {
    level_bits: AtomicU32,
    energy_bits: AtomicU32,
    onset: AtomicBool,
}

impl SharedBeatState {
    fn new() -> Self {
        Self {
            level_bits: AtomicU32::new(0.0f32.to_bits()),
            energy_bits: AtomicU32::new(0.0f32.to_bits()),
            onset: AtomicBool::new(false),
        }
    }

    fn store(&self, s: MediaBeatSample) {
        self.level_bits
            .store(s.level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.energy_bits
            .store(s.energy.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        if s.beat {
            self.onset.store(true, Ordering::Release);
        }
    }

    fn take(&self) -> MediaBeatSample {
        MediaBeatSample {
            level: f32::from_bits(self.level_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            energy: f32::from_bits(self.energy_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            beat: self.onset.swap(false, Ordering::AcqRel),
        }
    }
}

pub struct SensorHub {
    cmd_tx: Sender<SensorCommand>,
    latest: Arc<Mutex<Option<SensorSnapshot>>>,
    lyrics_ready: Arc<Mutex<Option<LyricsFetchResult>>>,
    expanded_flag: Arc<AtomicBool>,
    bloom_mode_flag: Arc<AtomicBool>,
    dock_active_flag: Arc<AtomicBool>,
    photo_widget_flag: Arc<AtomicBool>,
    live_beat: Arc<SharedBeatState>,
    join: Option<JoinHandle<()>>,
}

impl SensorHub {
    pub fn start(target_hwnd: HWND) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<SensorCommand>();
        let latest = Arc::new(Mutex::new(None));
        let lyrics_ready = Arc::new(Mutex::new(None));
        let expanded_flag = Arc::new(AtomicBool::new(false));
        let bloom_mode_flag = Arc::new(AtomicBool::new(false));
        let dock_active_flag = Arc::new(AtomicBool::new(false));
        let photo_widget_flag = Arc::new(AtomicBool::new(false));
        let live_beat = Arc::new(SharedBeatState::new());

        let hwnd_raw = target_hwnd.0 as usize;
        let latest_bg = Arc::clone(&latest);
        let lyrics_bg = Arc::clone(&lyrics_ready);
        let expanded_bg = Arc::clone(&expanded_flag);
        let bloom_bg = Arc::clone(&bloom_mode_flag);
        let dock_bg = Arc::clone(&dock_active_flag);
        let photo_bg = Arc::clone(&photo_widget_flag);
        let beat_bg = Arc::clone(&live_beat);

        let join = thread::Builder::new()
            .name("notch-sensors".to_string())
            .spawn(move || {
                run_worker(
                    hwnd_raw,
                    cmd_rx,
                    latest_bg,
                    lyrics_bg,
                    expanded_bg,
                    bloom_bg,
                    dock_bg,
                    photo_bg,
                    beat_bg,
                );
            })
            .ok();

        Self {
            cmd_tx,
            latest,
            lyrics_ready,
            expanded_flag,
            bloom_mode_flag,
            dock_active_flag,
            photo_widget_flag,
            live_beat,
            join,
        }
    }

    pub fn set_expanded(&self, expanded: bool) {
        let prev = self.expanded_flag.swap(expanded, Ordering::Relaxed);
        if expanded && !prev {
            let _ = self.cmd_tx.send(SensorCommand::RefreshNow);
        }
    }

    /// Memberi tahu sensor hub fitur Pro mana yang benar-benar aktif agar polling berat (foto, recycle bin, profil browser) 100% mati saat tidak dipakai.
    pub fn set_pro_flags(&self, dock_active: bool, photo_widget_active: bool) {
        self.dock_active_flag.store(dock_active, Ordering::Relaxed);
        self.photo_widget_flag
            .store(photo_widget_active, Ordering::Relaxed);
    }

    /// Memberi tahu sensor hub apakah mode visual Garis Bloom sedang tampil agar WASAPI Loopback dipantau real-time 30 Hz.
    pub fn set_bloom_mode(&self, active: bool) {
        let prev = self.bloom_mode_flag.swap(active, Ordering::Relaxed);
        if active && !prev {
            let _ = self.cmd_tx.send(SensorCommand::RefreshNow);
        }
    }

    /// Mengambil sampel beat WASAPI Loopback terbaru (`level`, `beat`, `energy`) secara lock-free (0 alokasi).
    pub fn take_live_beat(&self) -> MediaBeatSample {
        self.live_beat.take()
    }

    /// Membaca puncak energi audio live (`0.0..=1.0`) secara lock-free.
    pub fn live_beat_peak(&self) -> f32 {
        let s = self.live_beat.take();
        s.level.max(s.energy)
    }

    pub fn send(&self, cmd: SensorCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn take_latest(&self) -> Option<SensorSnapshot> {
        self.latest.lock().ok().and_then(|mut g| g.take())
    }

    /// Mengambil hasil fetch lirik LRCLIB non-blocking secara instan (`0 ms` tunggu siklus sensor).
    pub fn take_lyrics_result(&self) -> Option<LyricsFetchResult> {
        self.lyrics_ready.lock().ok().and_then(|mut g| g.take())
    }
}

impl Drop for SensorHub {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(SensorCommand::Shutdown);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_worker(
    hwnd_raw: usize,
    cmd_rx: Receiver<SensorCommand>,
    latest: Arc<Mutex<Option<SensorSnapshot>>>,
    lyrics_ready: Arc<Mutex<Option<LyricsFetchResult>>>,
    expanded_flag: Arc<AtomicBool>,
    bloom_mode_flag: Arc<AtomicBool>,
    dock_active_flag: Arc<AtomicBool>,
    photo_widget_flag: Arc<AtomicBool>,
    live_beat: Arc<SharedBeatState>,
) {
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };

    let mut sys_mon = SystemMetricsMonitor::default();
    let mut media_mon = MediaMonitor::default();
    let mut master_meter = MasterPeakMeter::default();
    let mut beat_loopback: Option<BeatLoopback> = None;
    let mut beat_endpoint_check = Instant::now();
    let mut beat_retry_after = Instant::now();
    let mut last_audio_activity = Instant::now() - Duration::from_secs(10);
    let mut clip_mon = ClipboardMonitor::default();
    let mut guard_mon = GuardRuntimeMonitor::default();
    let mut banner_sup = BannerSuppressor::new(BannerSuppressor::default_path());
    let mut notif_mon = WindowsNotificationMonitor::new();
    let mut last_notif_check = Instant::now() - Duration::from_secs(1);
    let mut sound_eng = SoundEngine::default();
    let mut taskbar_guard = TaskbarGuard::new(TaskbarGuard::default_marker());
    let mut lan_server: Option<LanTransferServer> = None;
    let mut voice_rec: Option<VoiceMemoRecorder> = None;

    let today_str = Local::now().format("%Y-%m-%d").to_string();
    let mut guard_doc = GuardDoc::load_or_default(&GuardDoc::default_path(), now_ms(), &today_str);
    let mut screen_time_enabled = true;

    let mut last_tokens_at = Instant::now() - Duration::from_secs(300);
    let mut tokens_ever_scanned = false;
    let tokens_async_busy = Arc::new(AtomicBool::new(false));
    let tokens_async_val = Arc::new(Mutex::new(crate::tokens_win::AiTokenTotals::default()));
    let mut last_downloads_at = Instant::now() - Duration::from_secs(60);
    let mut cached_downloads = Vec::new();
    let mut last_launcher_at = Instant::now() - Duration::from_secs(3600);
    let mut launcher_force_refresh = false;
    let launcher_async_busy = Arc::new(AtomicBool::new(false));
    let launcher_async_val: Arc<Mutex<Option<Vec<lumen_core::navigation::LauncherAppItem>>>> =
        Arc::new(Mutex::new(None));
    let mut last_dock_at = Instant::now() - Duration::from_secs(60);
    let mut last_wa_at = Instant::now() - Duration::from_secs(60);
    let mut last_lyrics_key = String::new();
    let mut last_clip_text = String::new();
    let mut last_master_vol: Option<u8> = get_master_volume_pct();
    let mut dock_polling_active = false;
    let mut dock_pinned_list: Vec<String> = Vec::new();
    let mut topbar_polling_active = false;
    let mut last_pro_extras_at = Instant::now() - Duration::from_secs(300);
    let mut last_photo_at = Instant::now() - Duration::from_secs(300);
    let mut ai_key_cached = has_saved_ai_key();
    let mut pending_memo_saved: Option<String> = None;

    // Buffer kejadian sekali-kirim yang muncul akibat perintah pengguna
    let mut pending_weather: Option<(i16, String)> = None;
    let mut pending_rates: Option<BTreeMap<String, f64>> = None;
    let mut pending_ocr: Option<String> = None;
    let mut pending_color: Option<String> = None;
    let mut pending_ai_reply: Option<String> = None;
    let mut pending_toast: Option<String> = None;
    let mut pending_clip_items: Vec<ClipboardContent> = Vec::new();
    let mut pending_shelf_files: Vec<PathBuf> = Vec::new();

    loop {
        let expanded = expanded_flag.load(Ordering::Relaxed);
        let sys = sys_mon.sample();
        let media = media_mon.sample();
        let privacy = read_privacy_status();
        if expanded {
            last_master_vol = get_master_volume_pct();
        }
        let master_vol = last_master_vol;

        let media_playing_now = media.playing;
        let master_peak_now = if media_playing_now || bloom_mode_flag.load(Ordering::Relaxed) {
            if let Some(lb) = beat_loopback.as_mut() {
                if let Ok(s) = lb.poll() {
                    if s.level > 0.008 || s.energy > 0.008 || s.beat {
                        last_audio_activity = Instant::now();
                    }
                    live_beat.store(s);
                    s.level.max(s.energy)
                } else {
                    beat_loopback = None;
                    beat_retry_after = Instant::now() + Duration::from_secs(2);
                    let p = master_meter.sample();
                    live_beat.store(MediaBeatSample {
                        level: p,
                        beat: false,
                        energy: p,
                    });
                    p
                }
            } else {
                let p = master_meter.sample();
                if p > 0.008 {
                    last_audio_activity = Instant::now();
                }
                live_beat.store(MediaBeatSample {
                    level: p,
                    beat: false,
                    energy: p,
                });
                p
            }
        } else {
            beat_loopback = None;
            live_beat.store(MediaBeatSample::default());
            0.0
        };
        let (audio_apps, session_peak) = if expanded || media_playing_now {
            sample_audio_sessions()
        } else {
            (Vec::new(), 0.0)
        };
        let beat_level = session_peak.max(master_peak_now);

        // Pindai token AI secara lazy (1x saat panel dibuka pertama kali, lalu maks 1x/90 dtk saat panel terbuka — 0% beban saat idle tertutup!)
        let should_scan_tokens =
            expanded && (!tokens_ever_scanned || last_tokens_at.elapsed() >= Duration::from_secs(90));
        if should_scan_tokens && !tokens_async_busy.swap(true, Ordering::AcqRel) {
            tokens_ever_scanned = true;
            last_tokens_at = Instant::now();
            let busy_bg = Arc::clone(&tokens_async_busy);
            let val_bg = Arc::clone(&tokens_async_val);
            let today_bg = Local::now().date_naive();
            let _ = thread::Builder::new()
                .name("notch-tokens-bg".to_string())
                .spawn(move || {
                    let totals = scan_ai_tokens_today(today_bg);
                    if let Ok(mut g) = val_bg.lock() {
                        *g = totals;
                    }
                    busy_bg.store(false, Ordering::Release);
                });
        }
        let cached_tokens = tokens_async_val
            .lock()
            .map(|g| *g)
            .unwrap_or_default();

        if last_downloads_at.elapsed() >= Duration::from_secs(25)
            || (expanded && last_downloads_at.elapsed() >= Duration::from_secs(2))
        {
            cached_downloads = scan_user_downloads();
            last_downloads_at = Instant::now();
        }

        if let Some(clip_item) = clip_mon.poll_new_content() {
            if let ClipboardContent::Text(ref txt) = clip_item {
                last_clip_text = txt.clone();
            }
            pending_clip_items.push(clip_item);
        }

        // Focus Guard + Screen Time aktif terus di latar (ringan, cache 0-alokasi & throttled UIA)
        let guard_upd = guard_mon.sample(&guard_doc, screen_time_enabled);

        // Launcher Start Menu + Desktop dipindai lazy hanya saat panel dibuka / diminta (maks 1x per 30 menit — 0 ekstraksi HICON saat idle!)
        let should_scan_launcher = launcher_force_refresh
            || (expanded && last_launcher_at.elapsed() >= Duration::from_secs(1_800));
        if should_scan_launcher && !launcher_async_busy.swap(true, Ordering::AcqRel) {
            launcher_force_refresh = false;
            last_launcher_at = Instant::now();
            let busy_bg = Arc::clone(&launcher_async_busy);
            let val_bg = Arc::clone(&launcher_async_val);
            let _ = thread::Builder::new()
                .name("notch-launcher-bg".to_string())
                .spawn(move || {
                    let apps = scan_start_menu_apps(96);
                    if let Ok(mut g) = val_bg.lock() {
                        *g = Some(apps);
                    }
                    busy_bg.store(false, Ordering::Release);
                });
        }
        let launcher_apps = launcher_async_val
            .lock()
            .ok()
            .and_then(|mut g| g.take());

        // Dock items disegarkan hanya saat Dock aktif atau panel terbuka
        let dock_on = dock_polling_active || dock_active_flag.load(Ordering::Relaxed);
        let dock_items = if (dock_on || expanded)
            && last_dock_at.elapsed() >= Duration::from_secs(3)
        {
            last_dock_at = Instant::now();
            Some(enumerate_dock_items(&dock_pinned_list))
        } else {
            None
        };

        // Ekstra Windows Pro (Downloads Stack, Recycle Bin, Profil Browser) HANYA dipindai saat Dock aktif atau panel terbuka!
        let (dock_downloads_entries, recycle_bin_stats, browser_profiles) =
            if (dock_on || expanded) && last_pro_extras_at.elapsed() >= Duration::from_secs(30) {
                last_pro_extras_at = Instant::now();
                (
                    Some(list_recent_downloads(8)),
                    Some(query_recycle_bin()),
                    Some(read_browser_profile_badges()),
                )
            } else {
                (None, None, None)
            };

        // Photo Gallery Widget (WinRT BitmapDecoder) HANYA dipindai jika widget Foto benar-benar diaktifkan user!
        let widget_photo = if photo_widget_flag.load(Ordering::Relaxed)
            && last_photo_at.elapsed() >= Duration::from_secs(120)
        {
            last_photo_at = Instant::now();
            load_latest_user_photo_bgra(240)
        } else {
            None
        };

        // WhatsApp incoming call detector tiap 8 detik (hemat EnumWindows saat idle)
        let wa_caller = if last_wa_at.elapsed() >= Duration::from_secs(8) {
            last_wa_at = Instant::now();
            detect_whatsapp_incoming_call()
        } else {
            None
        };

        // File baru yang diunggah dari HP lewat server LAN
        let lan_new_files: Vec<PathBuf> = lan_server
            .as_ref()
            .map(LanTransferServer::take_received_files)
            .unwrap_or_default();
        if !lan_new_files.is_empty() {
            pending_toast = Some(format!(
                "{} file diterima dari HP ke Rak File",
                lan_new_files.len()
            ));
        }

        let (active_window_app, active_window_title, active_window_menus) = if topbar_polling_active
        {
            let (a, t) = get_active_foreground_app();
            let menus = get_foreground_window_menus();
            (Some(a), Some(t), Some(menus))
        } else {
            (None, None, None)
        };

        let snap = SensorSnapshot {
            battery_pct: sys.battery_pct,
            battery_charging: sys.battery_charging,
            cpu_pct: sys.cpu_pct,
            ram_pct: sys.ram_pct,
            ram_used_gb: sys.ram_used_gb,
            ram_total_gb: sys.ram_total_gb,
            master_volume_pct: master_vol,
            media,
            audio_apps,
            beat_level,
            privacy,
            claude_tokens_today: cached_tokens.claude_today,
            codex_tokens_today: cached_tokens.codex_today,
            ai_est_cost_usd: cached_tokens.est_cost_usd,
            codex_limit_pct: cached_tokens.codex_limit_pct,
            downloads: cached_downloads.clone(),
            new_clipboard_items: std::mem::take(&mut pending_clip_items),
            shelf_add_files: std::mem::take(&mut pending_shelf_files),
            guard_alert: guard_upd.alert,
            guard_hosts_applied: guard_upd.hosts_applied,
            guard_helper_installed: guard_upd.helper_installed,
            guard_lock_remaining_secs: guard_upd.locked_remaining_secs,
            screen_time: guard_upd.screen_time,
            weather_update: pending_weather.take(),
            lyrics_update: None,
            rates_update: pending_rates.take(),
            ocr_result: pending_ocr.take(),
            picked_color_hex: pending_color.take(),
            lan_url: lan_server.as_ref().map(|s| s.url.clone()),
            lan_active: lan_server.is_some(),
            lan_new_files,
            ai_key_configured: ai_key_cached,
            ai_reply: pending_ai_reply.take(),
            wa_caller,
            launcher_apps,
            dock_items,
            active_window_app,
            active_window_title,
            active_window_menus,
            dock_downloads_entries,
            recycle_bin_stats,
            browser_profiles,
            widget_photo,
            voice_memo_recording: voice_rec.is_some(),
            voice_memo_saved: pending_memo_saved.take(),
            windows_notifications: notif_mon.poll(),
            toast_message: pending_toast.take(),
        };

        if let Ok(mut guard) = latest.lock() {
            let prev = guard.take();
            *guard = Some(merge_pending_snapshot(prev, snap));
        }
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut core::ffi::c_void)),
                WM_APP_SENSOR_UPDATE,
                WPARAM(0),
                LPARAM(0),
            );
        }

        // Adaptif hemat CPU: 1,2 dtk saat panel terbuka/lock aktif, 2,5 dtk saat idle + Guard, 4 dtk saat Guard off.
        // Saat musik aktif atau mode Garis Bloom tampil, lakukan sub-sampling puncak audio master 25 Hz (40 ms, 1 COM call mikro)
        // tanpa menjalankan ulang scan sistem/Guard/Downloads yang berat!
        let sleep_dur = if expanded || guard_upd.locked_remaining_secs > 0 {
            Duration::from_millis(1_200)
        } else if guard_doc.blocker.enabled {
            Duration::from_millis(3_000)
        } else {
            Duration::from_secs(4)
        };

        let deadline = Instant::now() + sleep_dur;
        let received_cmd = loop {
            let now_t = Instant::now();
            if now_t >= deadline {
                break Err(RecvTimeoutError::Timeout);
            }
            let rem = deadline.saturating_duration_since(now_t);
            let bloom_on = bloom_mode_flag.load(Ordering::Relaxed);
            let want_beat = media_playing_now || bloom_on;
            if !want_beat && beat_loopback.is_some() {
                beat_loopback = None;
                live_beat.store(MediaBeatSample::default());
            }
            let step = if media_playing_now
                || (bloom_on && last_audio_activity.elapsed() < Duration::from_secs(2))
            {
                rem.min(Duration::from_millis(34))
            } else if bloom_on {
                rem.min(Duration::from_millis(180))
            } else {
                rem.min(Duration::from_millis(350))
            };
            match cmd_rx.recv_timeout(step) {
                Err(RecvTimeoutError::Timeout) => {
                    // Cek perubahan clipboard sangat ringan (1 syscall GetClipboardSequenceNumber) agar Ctrl+C cepat tidak terlewat!
                    if clip_mon.has_changed() {
                        break Err(RecvTimeoutError::Timeout);
                    }
                    if last_notif_check.elapsed() >= Duration::from_millis(340) {
                        last_notif_check = Instant::now();
                        if notif_mon.has_changed() {
                            break Err(RecvTimeoutError::Timeout);
                        }
                    }
                    if media_playing_now || bloom_mode_flag.load(Ordering::Relaxed) {
                        if beat_endpoint_check.elapsed() >= Duration::from_secs(2) {
                            beat_endpoint_check = Instant::now();
                            if beat_loopback
                                .as_ref()
                                .is_some_and(|stream| !stream.is_default())
                            {
                                beat_loopback = None;
                            }
                        }
                        if beat_loopback.is_none() && Instant::now() >= beat_retry_after {
                            match BeatLoopback::start() {
                                Ok(lb) => {
                                    beat_loopback = Some(lb);
                                    beat_endpoint_check = Instant::now();
                                }
                                Err(_) => {
                                    beat_retry_after = Instant::now() + Duration::from_secs(2);
                                }
                            }
                        }
                        let sample = if let Some(lb) = beat_loopback.as_mut() {
                            match lb.poll() {
                                Ok(s) => s,
                                Err(_) => {
                                    beat_loopback = None;
                                    beat_retry_after = Instant::now() + Duration::from_secs(2);
                                    let p = master_meter.sample();
                                    MediaBeatSample {
                                        level: p,
                                        beat: false,
                                        energy: p,
                                    }
                                }
                            }
                        } else {
                            let p = master_meter.sample();
                            MediaBeatSample {
                                level: p,
                                beat: false,
                                energy: p,
                            }
                        };
                        if sample.level > 0.008 || sample.energy > 0.008 || sample.beat {
                            last_audio_activity = Instant::now();
                        }
                        live_beat.store(sample);
                    }
                }
                other => break other,
            }
        };

        match received_cmd {
            Ok(SensorCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(SensorCommand::RefreshNow) => continue,
            Ok(SensorCommand::Media(mcmd)) => {
                let _ = media_mon.control(mcmd);
                thread::sleep(Duration::from_millis(120));
            }
            Ok(SensorCommand::ToggleMutePid(pid)) => {
                let _ = toggle_mute_pid(pid);
            }
            Ok(SensorCommand::StepMasterVolume(delta)) => {
                if let Some(v) = step_master_volume(delta) {
                    last_master_vol = Some(v);
                    pending_toast = Some(format!("Volume Master: {v}%"));
                }
            }
            Ok(SensorCommand::SetMasterVolumePct(pct)) => {
                if let Some(v) = set_master_volume_pct(pct) {
                    last_master_vol = Some(v);
                }
            }
            Ok(SensorCommand::SetBrightness(pct)) => {
                if set_monitor_brightness(pct) {
                    pending_toast = Some(format!("Kecerahan: {pct}%"));
                } else {
                    pending_toast = Some("Kecerahan panel eksternal tidak didukung WMI".to_string());
                }
            }
            Ok(SensorCommand::SetDisplayProjection(mode)) => {
                if set_display_projection(mode) {
                    pending_toast = Some(format!("Proyeksi layar: {}", mode.label_id()));
                } else {
                    pending_toast = Some("Gagal menjalankan DisplaySwitch Windows".to_string());
                }
            }
            Ok(SensorCommand::CopyClipboard(text)) => {
                if copy_text_to_clipboard(&text) {
                    clip_mon.sync_sequence();
                    last_clip_text = text;
                    pending_toast = Some("Teks disalin ke clipboard".to_string());
                } else {
                    pending_toast = Some("Gagal menyalin teks (clipboard sedang sibuk)".to_string());
                }
            }
            Ok(SensorCommand::CopyClipboardFiles(paths)) => match copy_files_to_clipboard(&paths) {
                Ok(n) => {
                    clip_mon.sync_sequence();
                    pending_toast = Some(if n == 1 {
                        "1 berkas disalin — siap Ctrl+V!".to_string()
                    } else {
                        format!("{n} berkas disalin — siap Ctrl+V!")
                    });
                }
                Err(e) => pending_toast = Some(format!("Salin berkas gagal: {e}")),
            },
            Ok(SensorCommand::ReadClipboardToShelf) => match clip_mon.read_current_content() {
                Some(ClipboardContent::Files(paths)) => {
                    let existing: Vec<PathBuf> = paths
                        .into_iter()
                        .map(PathBuf::from)
                        .filter(|p| p.exists())
                        .collect();
                    if existing.is_empty() {
                        pending_toast =
                            Some("Berkas di clipboard sudah tidak ada di disk".to_string());
                    } else {
                        let cnt = existing.len();
                        pending_shelf_files.extend(existing);
                        pending_toast = Some(format!(
                            "{cnt} berkas dari clipboard dititipkan ke Rak"
                        ));
                    }
                }
                Some(ClipboardContent::Text(txt)) => {
                    let found = extract_existing_paths_from_text(&txt);
                    if !found.is_empty() {
                        let cnt = found.len();
                        pending_shelf_files.extend(found);
                        pending_toast = Some(format!(
                            "{cnt} berkas dari path clipboard dititipkan ke Rak"
                        ));
                    } else {
                        last_clip_text = txt.clone();
                        pending_clip_items.push(ClipboardContent::Text(txt));
                        pending_toast = Some(
                            "Clipboard berisi teks (tersimpan di Riwayat Copy, bukan berkas)"
                                .to_string(),
                        );
                    }
                }
                None => {
                    pending_toast =
                        Some("Clipboard kosong — salin berkas di Explorer dulu".to_string());
                }
            },
            Ok(SensorCommand::RefreshClipboardNow) => match clip_mon.read_current_content() {
                Some(item) => {
                    if let ClipboardContent::Text(ref t) = item {
                        last_clip_text = t.clone();
                    }
                    let label = match &item {
                        ClipboardContent::Files(v) => format!("{} berkas terbaca dari clipboard", v.len()),
                        ClipboardContent::Text(_) => "Teks clipboard saat ini diperbarui".to_string(),
                    };
                    pending_clip_items.push(item);
                    pending_toast = Some(label);
                }
                None => {
                    pending_toast = Some("Clipboard kosong atau terproteksi".to_string());
                }
            },
            Ok(SensorCommand::UpdateGuardConfig {
                doc,
                screen_time_enabled: st,
            }) => {
                guard_doc = *doc;
                screen_time_enabled = st;
                guard_mon.invalidate_config();
            }
            Ok(SensorCommand::InstallGuardHelper(cfg_path)) => {
                match trigger_install_guard_helper(&cfg_path) {
                    Ok(()) => {
                        pending_toast =
                            Some("Prompt UAC helper hosts dibuka — ikuti konfirmasi".to_string());
                    }
                    Err(e) => {
                        pending_toast = Some(format!("Pasang helper: {e}"));
                    }
                }
            }
            Ok(SensorCommand::SyncGuardHosts) => {
                let ok = trigger_sync_hosts_via_task();
                guard_mon.invalidate_config();
                pending_toast = Some(if ok {
                    "Daftar blokir hosts disinkronkan".to_string()
                } else {
                    "Helper hosts belum terpasang (klik Pasang Helper)".to_string()
                });
            }
            Ok(SensorCommand::SetHideWindowsBanners(on)) => {
                banner_sup.set_enabled(on);
                pending_toast = Some(if on {
                    "Banner notifikasi Windows disembunyikan".to_string()
                } else {
                    "Banner notifikasi Windows dipulihkan".to_string()
                });
            }
            Ok(SensorCommand::SetAmbientSound(kind)) => {
                sound_eng.set_ambient(kind);
            }
            Ok(SensorCommand::PlayTone(preset)) => {
                sound_eng.play_tone(preset);
            }
            Ok(SensorCommand::PlayLocalWav(path)) => {
                if !sound_eng.play_local_wav(&path) {
                    sound_eng.play_tone(lumen_core::settings::TonePreset::AdzanChime);
                }
            }
            Ok(SensorCommand::CompressShelfZip(paths)) => match compress_paths_to_zip(&paths) {
                Ok(out) => {
                    let fname = out
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("arsip.zip")
                        .to_string();
                    pending_shelf_files.push(out);
                    pending_toast = Some(format!("ZIP siap & masuk Rak: {fname}"));
                }
                Err(e) => pending_toast = Some(format!("Kompres gagal: {e}")),
            },
            Ok(SensorCommand::ConvertShelfFirst(path)) => match convert_shelf_file(&path) {
                Ok(out) => {
                    let fname = out
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("hasil")
                        .to_string();
                    pending_shelf_files.push(out);
                    pending_toast = Some(format!("Konversi masuk Rak: {fname}"));
                }
                Err(e) => pending_toast = Some(format!("Konversi gagal: {e}")),
            },
            Ok(SensorCommand::RunScreenSnipOcr) => match capture_screen_and_ocr() {
                Ok((path, text)) => {
                    if !text.is_empty() {
                        let _ = copy_text_to_clipboard(&text);
                        pending_ocr = Some(text);
                        pending_toast = Some("Snip tersimpan & teks OCR disalin!".to_string());
                    } else {
                        pending_toast = Some(format!(
                            "Snip tersimpan: {}",
                            path.file_name().and_then(|s| s.to_str()).unwrap_or("snip.bmp")
                        ));
                    }
                }
                Err(e) => pending_toast = Some(format!("Snip gagal: {e}")),
            },
            Ok(SensorCommand::PickCursorColor) => {
                if let Some((hex, _, _, _)) = sample_cursor_pixel_hex() {
                    let _ = copy_text_to_clipboard(&hex);
                    pending_color = Some(hex.clone());
                    pending_toast = Some(format!("Warna {hex} disalin ke clipboard"));
                }
            }
            Ok(SensorCommand::ToggleLanTransfer(enable)) => {
                if enable {
                    if lan_server.is_none() {
                        match LanTransferServer::start() {
                            Ok(srv) => {
                                pending_toast = Some("Server LAN Transfer HP aktif".to_string());
                                lan_server = Some(srv);
                            }
                            Err(e) => pending_toast = Some(format!("LAN gagal: {e}")),
                        }
                    }
                } else {
                    lan_server = None;
                    pending_toast = Some("Server LAN Transfer ditutup".to_string());
                }
            }
            Ok(SensorCommand::RefreshCurrencyRates) => match fetch_rates_frankfurter() {
                Ok(map) => {
                    pending_rates = Some(map);
                    pending_toast = Some("Kurs mata uang diperbarui".to_string());
                }
                Err(e) => pending_toast = Some(format!("Kurs offline: {e}")),
            },
            Ok(SensorCommand::RefreshWeather { lat, lon }) => {
                if let Ok(w) = fetch_weather_open_meteo(lat, lon) {
                    pending_weather = Some(w);
                }
            }
            Ok(SensorCommand::FetchLyrics {
                song_key,
                title,
                artist,
                duration_ms,
                force_retry,
            }) => {
                if force_retry || song_key != last_lyrics_key {
                    last_lyrics_key = song_key.clone();
                    let ready_slot = Arc::clone(&lyrics_ready);
                    let _ = thread::Builder::new()
                        .name("notch-lyrics-bg".to_string())
                        .spawn(move || {
                            let outcome = match fetch_lyrics_lrclib_smart(
                                &title,
                                &artist,
                                duration_ms,
                                force_retry,
                            ) {
                                Ok((lines, synced)) => LyricsFetchResult {
                                    song_key,
                                    lines,
                                    synced,
                                    failed: false,
                                },
                                Err(_) => LyricsFetchResult {
                                    song_key,
                                    lines: Vec::new(),
                                    synced: false,
                                    failed: true,
                                },
                            };
                            if let Ok(mut g) = ready_slot.lock() {
                                *g = Some(outcome);
                            }
                            unsafe {
                                let _ = PostMessageW(
                                    Some(HWND(hwnd_raw as *mut core::ffi::c_void)),
                                    WM_APP_SENSOR_UPDATE,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        });
                }
            }
            Ok(SensorCommand::SaveAiKeyFromClipboard) => {
                let txt = match clip_mon.read_current_content() {
                    Some(ClipboardContent::Text(s)) if !s.trim().is_empty() => s,
                    _ => last_clip_text.clone(),
                };
                match save_ai_key_dpapi(&txt) {
                    Ok(()) => {
                        ai_key_cached = true;
                        pending_toast = Some("API Key Gemini tersimpan terenkripsi DPAPI".to_string())
                    }
                    Err(e) => pending_toast = Some(e),
                }
            }
            Ok(SensorCommand::SaveAiKeyDirect(raw_key)) => match save_ai_key_dpapi(&raw_key) {
                Ok(()) => {
                    ai_key_cached = true;
                    pending_toast = Some("API Key Gemini tersimpan terenkripsi DPAPI".to_string());
                }
                Err(e) => pending_toast = Some(e),
            },
            Ok(SensorCommand::AskAiFromClipboard { mode, fast_model }) => {
                let prompt = match clip_mon.read_current_content() {
                    Some(ClipboardContent::Text(s)) if !s.trim().is_empty() => s,
                    _ => last_clip_text.clone(),
                };
                match ask_gemini_byok_mode(&prompt, mode, fast_model) {
                    Ok(ans) => {
                        if copy_text_to_clipboard(&ans) {
                            clip_mon.sync_sequence();
                        }
                        pending_ai_reply = Some(ans);
                        pending_toast = Some("Jawaban AI disalin ke clipboard".to_string());
                    }
                    Err(e) => {
                        pending_ai_reply = Some(e.clone());
                        pending_toast = Some(e);
                    }
                }
            }
            Ok(SensorCommand::AskAiPrompt {
                prompt,
                mode,
                fast_model,
            }) => match ask_gemini_byok_mode(&prompt, mode, fast_model) {
                Ok(ans) => {
                    let _ = copy_text_to_clipboard(&ans);
                    pending_ai_reply = Some(ans);
                    pending_toast = Some("Jawaban AI disalin ke clipboard".to_string());
                }
                Err(e) => {
                    pending_ai_reply = Some(e.clone());
                    pending_toast = Some(e);
                }
            },
            Ok(SensorCommand::CropSnipOcr {
                screen_w,
                screen_h,
                screen_bgra,
                x,
                y,
                w,
                h,
            }) => match crop_save_and_ocr_region(screen_w, screen_h, &screen_bgra, x, y, w, h) {
                Ok((path, ocr)) => {
                    if !ocr.is_empty() {
                        let _ = copy_text_to_clipboard(&ocr);
                        pending_ocr = Some(ocr);
                        pending_toast = Some("Potongan disimpan + teks OCR disalin".to_string());
                    } else {
                        pending_toast = Some(format!(
                            "Potongan tersimpan: {}",
                            path.file_name().and_then(|s| s.to_str()).unwrap_or("snip.bmp")
                        ));
                    }
                }
                Err(e) => pending_toast = Some(e),
            },
            Ok(SensorCommand::ToggleVoiceMemo) => {
                if let Some(rec) = voice_rec.take() {
                    if let Some(saved) = rec.stop_and_save() {
                        let name = saved
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Memo.wav")
                            .to_string();
                        pending_memo_saved = Some(saved.to_string_lossy().into_owned());
                        pending_toast = Some(format!("Memo suara disimpan: {name}"));
                    } else {
                        pending_toast = Some("Rekaman terlalu pendek".to_string());
                    }
                } else {
                    match VoiceMemoRecorder::start() {
                        Ok(rec) => {
                            voice_rec = Some(rec);
                            pending_toast = Some("Merekam memo suara offline (.WAV)...".to_string());
                        }
                        Err(e) => pending_toast = Some(e),
                    }
                }
            }
            Ok(SensorCommand::RefreshLauncherApps) => {
                launcher_force_refresh = true;
            }
            Ok(SensorCommand::SetTopBarPolling(on)) => {
                topbar_polling_active = on;
            }
            Ok(SensorCommand::ApplyWallpaper { kind, grain }) => {
                match generate_and_apply_wallpaper(kind, grain) {
                    Ok(_) => {
                        pending_toast = Some(format!("Wallpaper {} diterapkan", kind.label_id()));
                    }
                    Err(e) => pending_toast = Some(format!("Wallpaper gagal: {e}")),
                }
            }
            Ok(SensorCommand::SetTaskbarHidden(hide)) => {
                taskbar_guard.set_hidden(hide);
                pending_toast = Some(if hide {
                    "Taskbar disembunyikan (otomatis pulih saat keluar)".to_string()
                } else {
                    "Taskbar Windows dipulihkan".to_string()
                });
            }
            Ok(SensorCommand::RefreshDockItems(pinned)) => {
                dock_polling_active = true;
                dock_pinned_list = pinned;
                last_dock_at = Instant::now() - Duration::from_secs(60);
            }
            Ok(SensorCommand::RefreshProExtras) => {
                last_pro_extras_at = Instant::now() - Duration::from_secs(300);
                last_photo_at = Instant::now() - Duration::from_secs(300);
            }
            Ok(SensorCommand::EmptyRecycleBin) => {
                if empty_recycle_bin() {
                    last_pro_extras_at = Instant::now() - Duration::from_secs(300);
                    pending_toast = Some("Recycle Bin berhasil dikosongkan".to_string());
                } else {
                    pending_toast = Some("Recycle Bin sudah kosong atau batal".to_string());
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }

    guard_mon.flush();
    banner_sup.restore();
    sound_eng.stop();
    taskbar_guard.set_hidden(false);
    drop(voice_rec);
    drop(lan_server);

    if com_ok {
        unsafe {
            CoUninitialize();
        }
    }
}

/// Menggabungkan snapshot baru dengan snapshot sebelumnya yang belum sempat dibaca UI thread (`WM_APP_SENSOR_UPDATE`)
/// agar event sekali-kirim (terutama `windows_notifications` backlog/toast baru, `guard_alert`, `toast_message`,
/// `picked_color_hex`, `lyrics_update`, dll.) TIDAK PERNAH tertimpa dan hilang!
fn merge_pending_snapshot(
    prev: Option<SensorSnapshot>,
    mut next: SensorSnapshot,
) -> SensorSnapshot {
    let Some(prev) = prev else {
        return next;
    };
    next.windows_notifications = match (prev.windows_notifications, next.windows_notifications) {
        (Some(p), None) => Some(p),
        (None, Some(n)) => Some(n),
        (Some((mut p_items, p_init)), Some((n_items, n_init))) => {
            p_items.extend(n_items);
            Some((p_items, p_init && n_init))
        }
        (None, None) => None,
    };
    if !prev.new_clipboard_items.is_empty() {
        let mut combined = prev.new_clipboard_items;
        combined.extend(next.new_clipboard_items);
        next.new_clipboard_items = combined;
    }
    if !prev.shelf_add_files.is_empty() {
        let mut combined = prev.shelf_add_files;
        combined.extend(next.shelf_add_files);
        next.shelf_add_files = combined;
    }
    if next.guard_alert.is_none() {
        next.guard_alert = prev.guard_alert;
    }
    if next.weather_update.is_none() {
        next.weather_update = prev.weather_update;
    }
    if next.lyrics_update.is_none() {
        next.lyrics_update = prev.lyrics_update;
    }
    if next.rates_update.is_none() {
        next.rates_update = prev.rates_update;
    }
    if next.ocr_result.is_none() {
        next.ocr_result = prev.ocr_result;
    }
    if next.picked_color_hex.is_none() {
        next.picked_color_hex = prev.picked_color_hex;
    }
    if !prev.lan_new_files.is_empty() {
        let mut combined = prev.lan_new_files;
        combined.extend(next.lan_new_files);
        next.lan_new_files = combined;
    }
    if next.ai_reply.is_none() {
        next.ai_reply = prev.ai_reply;
    }
    if next.voice_memo_saved.is_none() {
        next.voice_memo_saved = prev.voice_memo_saved;
    }
    if next.toast_message.is_none() {
        next.toast_message = prev.toast_message;
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::notifications::{WindowsNotifCategory, WindowsNotificationItem};

    #[test]
    fn merge_pending_snapshot_never_drops_undelivered_windows_notifications() {
        let item = WindowsNotificationItem {
            id: 42,
            app_id: "5319275A.WhatsAppDesktop!App".into(),
            app_name: "WhatsApp".into(),
            title: "Budi".into(),
            body: "Halo".into(),
            arrival_unix_ms: 1_700_000_000_000,
            category: WindowsNotifCategory::Message,
            unread: true,
        };
        let s1 = SensorSnapshot {
            windows_notifications: Some((vec![item.clone()], true)),
            toast_message: Some("Init".into()),
            ..SensorSnapshot::default()
        };
        // Simulasi loop worker ke-2 datang sebelum UI sempat membaca s1 (mis. saat startup kirim UpdateGuardConfig)
        let s2 = SensorSnapshot {
            windows_notifications: None,
            toast_message: None,
            ..SensorSnapshot::default()
        };
        let merged = merge_pending_snapshot(Some(s1), s2);
        let (notifs, is_init) = merged
            .windows_notifications
            .expect("windows_notifications backlog TIDAK BOLEH tertimpa None!");
        assert!(is_init);
        assert_eq!(notifs.len(), 1);
        assert_eq!(notifs[0].id, 42);
        assert_eq!(merged.toast_message.as_deref(), Some("Init"));
    }

    #[test]
    fn merge_pending_snapshot_preserves_rapid_clipboard_and_shelf_events() {
        let s1 = SensorSnapshot {
            new_clipboard_items: vec![ClipboardContent::Text("teks-1".into())],
            shelf_add_files: vec![PathBuf::from("C:\\tmp\\arsip.zip")],
            ..SensorSnapshot::default()
        };
        let s2 = SensorSnapshot {
            new_clipboard_items: vec![ClipboardContent::Files(vec!["C:\\tmp\\foto.png".into()])],
            shelf_add_files: vec![PathBuf::from("C:\\tmp\\konversi.pdf")],
            ..SensorSnapshot::default()
        };
        let merged = merge_pending_snapshot(Some(s1), s2);
        assert_eq!(merged.new_clipboard_items.len(), 2);
        assert_eq!(
            merged.new_clipboard_items[0],
            ClipboardContent::Text("teks-1".into())
        );
        assert_eq!(
            merged.new_clipboard_items[1],
            ClipboardContent::Files(vec!["C:\\tmp\\foto.png".into()])
        );
        assert_eq!(merged.shelf_add_files.len(), 2);
    }
}
