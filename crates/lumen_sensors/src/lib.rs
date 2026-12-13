// [Diubah oleh Gemini - 2026-12-13] Tambah dukungan Copy File (CF_HDROP), baca clipboard ke Rak File, & hasil kompres/konversi otomatis masuk Rak File

pub mod audio_synth;
pub mod audio_win;
pub mod banner_win;
pub mod beat_win;
pub mod clipboard_win;
pub mod desktop_pro_win;
pub mod downloads_win;
pub mod file_tools_win;
pub mod guard_win;
pub mod hub;
pub mod lan_transfer;
pub mod media_win;
pub mod net_win;
pub mod notifications_win;
pub mod privacy_win;
pub mod snip_ocr_win;
pub mod system_win;
pub mod tokens_win;
pub mod voice_memo_win;

pub use crate::clipboard_win::ClipboardContent;
use lumen_core::dock::{
    BgraBitmap, BrowserProfileBadge, DisplayProjectionMode, DockAppItem, DownloadStackEntry,
    RecycleBinStats, WallpaperKind,
};
use lumen_core::guard::{GuardAlert, GuardDoc};
use lumen_core::navigation::{AudioAppEntry, DownloadStatusItem, LauncherAppItem, LyricLine};
use lumen_core::notifications::WindowsNotificationItem;
use lumen_core::screentime::ScreenTimeDay;
use lumen_core::settings::{AiPromptMode, AmbientSoundKind, TonePreset};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Pesan Win32 (`WM_APP + 20`) untuk membangunkan UI saat ada snapshot sensor baru.
pub const WM_APP_SENSOR_UPDATE: u32 = 0x8000 + 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
}

#[derive(Debug, Clone)]
pub enum SensorCommand {
    Media(MediaCommand),
    ToggleMutePid(u32),
    StepMasterVolume(i8),
    SetMasterVolumePct(u8),
    SetBrightness(u8),
    SetDisplayProjection(DisplayProjectionMode),
    CopyClipboard(String),
    CopyClipboardFiles(Vec<PathBuf>),
    ReadClipboardToShelf,
    RefreshClipboardNow,
    UpdateGuardConfig {
        doc: Box<GuardDoc>,
        screen_time_enabled: bool,
    },
    InstallGuardHelper(PathBuf),
    SyncGuardHosts,
    SetHideWindowsBanners(bool),
    SetAmbientSound(AmbientSoundKind),
    PlayTone(TonePreset),
    PlayLocalWav(PathBuf),
    CompressShelfZip(Vec<PathBuf>),
    ConvertShelfFirst(PathBuf),
    RunScreenSnipOcr,
    PickCursorColor,
    ToggleLanTransfer(bool),
    RefreshCurrencyRates,
    RefreshWeather {
        lat: f64,
        lon: f64,
    },
    FetchLyrics {
        song_key: String,
        title: String,
        artist: String,
        duration_ms: u64,
        force_retry: bool,
    },
    SaveAiKeyFromClipboard,
    SaveAiKeyDirect(String),
    AskAiFromClipboard {
        mode: AiPromptMode,
        fast_model: bool,
    },
    AskAiPrompt {
        prompt: String,
        mode: AiPromptMode,
        fast_model: bool,
    },
    CropSnipOcr {
        screen_w: u32,
        screen_h: u32,
        screen_bgra: Arc<Vec<u8>>,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
    ToggleVoiceMemo,
    RefreshLauncherApps,
    SetTopBarPolling(bool),
    ApplyWallpaper {
        kind: WallpaperKind,
        grain: bool,
    },
    SetTaskbarHidden(bool),
    RefreshDockItems(Vec<String>),
    RefreshProExtras,
    EmptyRecycleBin,
    RefreshNow,
    Shutdown,
}

#[derive(Debug, Clone)]
pub struct LyricsFetchResult {
    pub song_key: String,
    pub lines: Vec<LyricLine>,
    pub synced: bool,
    pub failed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MediaSnapshot {
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub source_name: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub artwork: Option<Arc<BgraBitmap>>,
}

#[derive(Debug, Clone, Default)]
pub struct PrivacySnapshot {
    pub cam_active: bool,
    pub mic_active: bool,
    pub cam_app: Option<String>,
    pub mic_app: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SensorSnapshot {
    pub battery_pct: u8,
    pub battery_charging: bool,
    pub cpu_pct: u8,
    pub ram_pct: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub master_volume_pct: Option<u8>,
    pub media: MediaSnapshot,
    pub audio_apps: Vec<AudioAppEntry>,
    pub beat_level: f32,
    pub privacy: PrivacySnapshot,
    pub claude_tokens_today: u64,
    pub codex_tokens_today: u64,
    pub ai_est_cost_usd: f64,
    pub codex_limit_pct: Option<u8>,
    pub downloads: Vec<DownloadStatusItem>,
    pub new_clipboard_items: Vec<ClipboardContent>,
    pub shelf_add_files: Vec<PathBuf>,
    // --- Focus Guard + Screen Time ---
    pub guard_alert: Option<GuardAlert>,
    pub guard_hosts_applied: bool,
    pub guard_helper_installed: bool,
    pub guard_lock_remaining_secs: u64,
    pub screen_time: Option<ScreenTimeDay>,
    // --- Fitur Lanjutan & Suite Pro ---
    pub weather_update: Option<(i16, String)>,
    pub lyrics_update: Option<LyricsFetchResult>,
    pub rates_update: Option<BTreeMap<String, f64>>,
    pub ocr_result: Option<String>,
    pub picked_color_hex: Option<String>,
    pub lan_url: Option<String>,
    pub lan_active: bool,
    pub lan_new_files: Vec<PathBuf>,
    pub ai_key_configured: bool,
    pub ai_reply: Option<String>,
    pub wa_caller: Option<String>,
    pub launcher_apps: Option<Vec<LauncherAppItem>>,
    pub dock_items: Option<Vec<DockAppItem>>,
    pub active_window_app: Option<String>,
    pub active_window_title: Option<String>,
    pub active_window_menus: Option<Vec<String>>,
    pub dock_downloads_entries: Option<Vec<DownloadStackEntry>>,
    pub recycle_bin_stats: Option<RecycleBinStats>,
    pub browser_profiles: Option<Vec<BrowserProfileBadge>>,
    pub widget_photo: Option<Arc<BgraBitmap>>,
    pub voice_memo_recording: bool,
    pub voice_memo_saved: Option<String>,
    pub windows_notifications: Option<(Vec<WindowsNotificationItem>, bool)>,
    pub toast_message: Option<String>,
}
