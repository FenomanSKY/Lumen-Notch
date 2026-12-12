// [Diubah oleh Gemini - 2026-12-13] Lirik otomatis real-time + Aksi & state Rak File multi-item (salin file, hapus satuan, +Clip, pagination) & Riwayat Clipboard Teks+File

use crate::aya_idle::{
    AmbientCenterEyesState, IntroHelloState, LyricSlideState, PeriodicPeekState,
    TactileCapsuleState,
};
use crate::bloom::{BloomPulse, MediaBeatSample};
use crate::calendar_id::{
    default_ics_path, format_next_holiday, load_local_ics, CalendarEvent, ClipboardVault, FileShelf,
};
use crate::companion::{CompanionState, CompanionTickCtx};
use crate::dock::{
    BgraBitmap, BrowserProfileBadge, DesktopWidgetKind, DisplayProjectionMode, DockAppItem,
    DockStackKind, DownloadStackEntry, RecycleBinStats,
};
use crate::finance::{FinanceLedger, TxKind};
use std::sync::Arc;
use crate::guard::{
    blocker_delay_ms, now_ms, pick_daily_quote, validate_domain, DailyQuote, GuardAlert, GuardDoc,
    GuardEntryKind, StrictMode,
};
use crate::i18n::{page_label, t, TextKey};
use crate::interaction::{DragDodgeController, ReleaseOutcome};
use crate::layout::RectF;
use crate::notes::NotesVault;
use crate::notifications::{
    is_whatsapp_call_notification, NotifFilterTab, NotificationCenterState,
    WindowsNotificationItem,
};
use crate::physics::{Spring1D, SpringConfig};
use crate::prayer::{
    calculate_kemenag, PrayerSchedule, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS,
};
use crate::prompter::PrompterState;
use crate::qr::{encode_qr, QrMatrix};
use crate::screentime::ScreenTimeDay;
use crate::settings::{
    Language, NavBarStyle, NotchPage, NotchShape, NotifUiStyle, Settings, SurfaceMaterial,
    ThemeMode,
};
use crate::wellness::WellnessState;
use chrono::{DateTime, Local, NaiveDate, NaiveTime, Timelike};

/// Satu baris lirik tersinkronisasi (LRCLIB).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LyricLine {
    pub at_ms: u64,
    pub text: String,
}

/// Satu aplikasi Start Menu untuk Launcher & Launchpad cepat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherAppItem {
    pub name: String,
    pub path: String,
    pub icon: Option<Arc<BgraBitmap>>,
}

/// Fokus kotak teks di dalam jendela Pengaturan (tambah domain / cari domain terblokir).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsInlineFocus {
    GuardAddDomain,
    GuardSearch,
}

/// Mode input teks inline di dalam Notch (tanpa harus salin ke clipboard dulu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InlineInputMode {
    GuardAddDomain,
    GuardAddKeyword,
    NoteAddTask,
    FinanceAddEntry,
    AiAskPrompt,
    AiSetApiKey,
}

impl InlineInputMode {
    pub fn title(self) -> &'static str {
        match self {
            Self::GuardAddDomain => "Blokir Domain Baru",
            Self::GuardAddKeyword => "Blokir Kata Kunci Baru",
            Self::NoteAddTask => "Tambah Tugas / Catatan",
            Self::FinanceAddEntry => "Catat Keuangan (-/+ nominal)",
            Self::AiAskPrompt => "Tanya Asisten AI (BYOK)",
            Self::AiSetApiKey => "Simpan API Key Gemini (DPAPI)",
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Self::GuardAddDomain => "Contoh: reddit.com lalu Enter...",
            Self::GuardAddKeyword => "Contoh: judol, slot gacor, shorts lalu Enter...",
            Self::NoteAddTask => "Ketik tugas hari ini lalu Enter...",
            Self::FinanceAddEntry => "Contoh: -25000 kopi atau +150000 proyek",
            Self::AiAskPrompt => "Ketik pertanyaan / teks lalu Enter...",
            Self::AiSetApiKey => "Tempel AIza... (Ctrl+V) lalu Enter...",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineInputState {
    pub mode: InlineInputMode,
    pub text: String,
}

impl InlineInputState {
    pub fn new(mode: InlineInputMode) -> Self {
        Self {
            mode,
            text: String::new(),
        }
    }

    pub fn push_char(&mut self, ch: char) {
        if !ch.is_control() && self.text.chars().count() < 240 {
            self.text.push(ch);
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }
}

/// Mem-parsing input keuangan singkat seperti `-25000 kopi` atau `+150.000 freelance`.
pub fn parse_quick_finance_input(raw: &str) -> Option<(TxKind, i64, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let num_tok = parts.next()?.trim();
    let note = parts.next().unwrap_or("").trim();
    let (kind, rest) = if let Some(r) = num_tok.strip_prefix('+') {
        (TxKind::Income, r)
    } else if let Some(r) = num_tok.strip_prefix('-') {
        (TxKind::Expense, r)
    } else {
        (TxKind::Expense, num_tok)
    };
    let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
    let amount: i64 = digits.parse().ok()?;
    if amount <= 0 {
        return None;
    }
    let label = if note.is_empty() {
        if kind == TxKind::Income {
            "Pemasukan".to_string()
        } else {
            "Pengeluaran".to_string()
        }
    } else {
        note.to_string()
    };
    Some((kind, amount, label))
}

/// Memformat warna RGB menjadi string HSL ringkas untuk Color Picker Loupe.
pub fn format_hsl_from_rgb(r: u8, g: u8, b: u8) -> String {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    let (h, s) = if d.abs() < 1e-5 {
        (0.0, 0.0)
    } else {
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h_raw = if (max - rf).abs() < 1e-5 {
            ((gf - bf) / d) % 6.0
        } else if (max - gf).abs() < 1e-5 {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        };
        let mut h = h_raw * 60.0;
        if h < 0.0 {
            h += 360.0;
        }
        (h, s)
    };
    format!(
        "hsl({}°, {}%, {}%)",
        h.round() as i32,
        (s * 100.0).round() as i32,
        (l * 100.0).round() as i32
    )
}

/// Satu aplikasi bersuara dari WASAPI untuk halaman Musik.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioAppEntry {
    pub pid: u32,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
}

/// Satu unduhan browser dari folder Downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadStatusItem {
    pub name: String,
    pub size_bytes: u64,
    pub active: bool,
}

/// ID aksi perintah di seluruh UI (Notch, Header, Settings, Command Palette, & Modul 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiAction {
    SelectPage(NotchPage),
    PrevPage,
    NextPage,
    ToggleHideToLine,
    TogglePin,
    ToggleNookWide,
    ToggleNavStyle,
    OpenSettings,
    OpenPalette,
    ClosePalette,
    CollapseNotch,
    SetShape(NotchShape),
    SetMaterial(SurfaceMaterial),
    SetTheme(ThemeMode),
    SetLanguage(Language),
    ToggleDragAside,
    CycleDragDelay,
    ToggleClickToOpen,
    ToggleFastMotion,
    SelectSettingsTab(usize),
    SelectFocusSubTab(usize),
    ToggleFilesSubTab,
    ToggleSystemSubTab,
    SetPomodoroMinutes(u32),
    SelectToolsFilter(usize),
    ToggleMusicMixer,
    ToggleQuietMode,
    QuickActionMirror,
    QuickActionDictate,
    QuickActionFocus,
    QuickActionShelf,
    // --- Aksi live Modul 2 (adapt-core-23) ---
    MediaPrev,
    MediaTogglePlay,
    MediaNext,
    MediaDismissCurrent,
    ToggleLyricsMode,
    ToggleFloatingLyrics,
    CycleAmbientSound,
    AudioToggleMute(usize),
    MasterVolumeStep(i8),
    BrightnessStep(i8),
    PomodoroToggle,
    PomodoroReset,
    StreakCheckIn,
    StreakNextQuote,
    StreakToggleBreathing,
    StreakResisted,
    StreakRelapse,
    // --- Focus Guard 3-tingkat & Pemblokir Website (fitur unik MacBook Notch) ---
    GuardToggleEnabled,
    GuardCycleStrictMode,
    GuardSetStrictMode(StrictMode),
    GuardAddDomainFromClipboard,
    GuardInstallHostsHelper,
    GuardCancelPending,
    GuardDismissAlert,
    WaterAdd250,
    Eye20Toggle,
    PlayTestTone,
    CycleTonePreset,
    ShelfOpen(usize),
    ShelfCopyFile(usize),
    ShelfCopyAll,
    ShelfRemove(usize),
    ShelfAddFromClipboard,
    ShelfPageDelta(i8),
    ShelfCompressZip,
    ShelfConvertFirst,
    ShelfClear,
    ToggleFilesRightTab,
    ClipboardCopy(usize),
    ClipboardRemove(usize),
    ClipboardSendToShelf(usize),
    ClipboardPageDelta(i8),
    ClipboardRefreshNow,
    ClipboardClear,
    // --- Catatan, To-Do & Sticky Note ---
    NoteAddFromClipboard,
    NoteToggleTask(usize),
    NoteCycleActive,
    NoteToggleSticky,
    // --- Fase 2: Utilitas & Konektivitas ala Aya ---
    ToolScreenSnipOcr,
    ToolColorPicker,
    ToolTogglePrompter,
    PrompterTogglePlay,
    PrompterSpeedDelta(i8),
    PrompterLoadClipboard,
    ToolCameraMirror,
    ToolDictationTrigger,
    ToolToggleLanTransfer,
    ToolAiAskClipboard,
    ToolAiSaveKeyFromClipboard,
    FinanceAddExpense50k,
    FinanceAddIncome100k,
    FinanceCycleCurrency,
    FinanceRefreshRates,
    ToggleHideWindowsBanners,
    LaunchApp(usize),
    // --- Fase 3: Dock macOS, Control Center, Standby, Desktop Widget, Wallpaper ---
    ToggleDock,
    ToggleDockMagnify,
    ToggleDockHideTaskbar,
    DockActivateItem(usize),
    ToggleStandby,
    ToggleDesktopWidget,
    CycleWallpaperKind,
    ApplyProceduralWallpaper,
    ControlCenterLockPc,
    ControlCenterSleepPc,
    ControlCenterNightLight,
    ControlCenterOpenWifi,
    WhatsAppCallDismiss,
    // --- Flagship v2.1: Inline Input, Top Bar, Launchpad, Stacks, Voice Memo, ICS, Autostart ---
    OpenInlineInput(InlineInputMode),
    CancelInlineInput,
    SubmitInlineInput,
    GuardRemoveCustomDomain(usize),
    GuardRemoveCustomKeyword(usize),
    AiCycleMode,
    AiToggleModel,
    ToggleTopBar,
    ToggleLaunchpad,
    LaunchpadActivate(usize),
    CycleDesktopWidgetMode,
    ToggleVoiceMemo,
    ToggleStartWithWindows,
    OpenDownloadsFolder,
    OpenRecycleBin,
    ImportIcsFromClipboard,
    // --- Anti-Porn 18+ & Pengelola Daftar Domain di Pengaturan ---
    GuardToggleAntiPorn,
    GuardListFilter(usize),
    GuardListPageDelta(i8),
    GuardRemoveVisibleRow(usize),
    SettingsFocusGuardAdd,
    SettingsFocusGuardSearch,
    SettingsSubmitGuardAdd,
    OpenGuardSettings,
    // --- Launcher Berikon Asli & Pengaturan Pin Aplikasi ---
    LauncherPageDelta(i8),
    LauncherTogglePin(usize),
    SettingsUtilitiesSubTab(usize),
    SettingsLauncherPageDelta(i8),
    OpenLauncherSettings,
    // --- Windows Pro Suite (Dock Pro, Stacks, Top Bar Control Center Flyout, Multi-Widget 10+, Wallpaper Studio) ---
    CycleDockMaterial,
    DockTogglePinItem(usize),
    DockCloseItem(usize),
    DockMinimizeItem(usize),
    DockToggleStack(DockStackKind),
    DockCloseStack,
    DockOpenDownloadEntry(usize),
    DockEmptyRecycleBin,
    ToggleControlCenterFlyout,
    ControlCenterSetVolumePct(u8),
    ControlCenterSetBrightnessPct(u8),
    ControlCenterOpenBluetooth,
    ControlCenterSetProjection(DisplayProjectionMode),
    ControlCenterRestartPc,
    SettingsProSubTab(usize),
    WidgetToggleKind(DesktopWidgetKind),
    WidgetRemoveId(u32),
    WidgetCycleSizeId(u32),
    WidgetClearAll,
    ExportLayoutJson,
    ImportLayoutJson,
    ToggleWallpaperGrain,
    CycleWallpaperRotate,
    ToggleCapsLockHud,
    // --- Idle Companion Interaktif, 5 Gaya UI Notif & Filter Kondisi Lapangan ---
    SettingsGeneralSubTab(usize),
    SetNotifUiStyle(NotifUiStyle),
    ToggleIdleCompanion,
    TogglePrayerReminder,
    ToggleNotifGreeting,
    ToggleNotifTypingCare,
    ToggleNotifMusic,
    ToggleNotifWellnessBattery,
    ToggleNotifWindows,
    ToggleNotifEdgeBloom,
    CycleNotifEdgeBloomMode,
    CycleNotifEdgeBloomIntensity,
    CompanionTestGreeting,
    CompanionTestPrayerReminder,
    CompanionTestTypingCare,
    CompanionTestMusic,
    CompanionTestWater,
    CompanionTestWindowsNotif,
    CycleIdleBloomDelay,
    PreviewIdleBloom,
    // --- Pusat Notifikasi Windows Nyata, Animasi Idle Aya Notch & Fitur Pro ---
    NotifSetFilter(NotifFilterTab),
    NotifMarkAllRead,
    NotifMarkRead(u64),
    NotifDismiss(u64),
    NotifClearAll,
    PreviewIntroHello,
    PreviewCenterEyesHai,
    ToggleIdleLyrics,
    LyricsOffsetDelta(i32),
    LyricsReload,
    StartTaskFocus(usize),
    SelectRecentColor(usize),
    ToggleInlinePrompter,
    PrompterReset,
    QuitApp,
}

/// Status sinkronisasi lirik lagu otomatis (LRCLIB + cache lokal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LyricsLoadStatus {
    #[default]
    Idle,
    Loading,
    Synced,
    Plain,
    NotFound,
}

/// Satu entri perintah di dalam Command Palette (`Ctrl+K`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCommand {
    pub title: String,
    pub subtitle: String,
    pub action: UiAction,
    pub shortcut: &'static str,
}

/// State runtime lengkap untuk shell UI Modul 1 (siap dihubungkan ke sensor Modul 2).
#[derive(Debug, Clone)]
pub struct ShellState {
    pub settings: Settings,
    pub expanded: bool,
    pub expand_spring: Spring1D,
    pub drag: DragDodgeController,
    pub active_page: NotchPage,
    pub settings_open: bool,
    pub settings_tab: usize,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_selected: usize,
    pub hovered_action: Option<UiAction>,
    /// Progres animasi hover halus (`0.0..=1.0`, ~110 ms) saat kursor menyentuh tombol/menu.
    pub hover_anim_t: f32,
    last_hovered_action: Option<UiAction>,
    pub focus_sub_tab: usize,
    pub tools_filter: usize,
    pub music_show_mixer: bool,
    pub quiet_mode: bool,
    /// Data live/preview yang diisi sensor Windows (`notch_sensors`) atau demo QA.
    pub live_clock: String,
    pub live_date: String,
    pub battery_pct: u8,
    pub battery_charging: bool,
    pub weather_temp_c: i16,
    pub weather_desc: String,
    pub music_playing: bool,
    pub music_title: String,
    pub music_artist: String,
    pub music_source: String,
    pub music_progress: f32,
    pub music_position_ms: u64,
    pub music_duration_ms: u64,
    pub beat_level: f32,
    pub audio_apps: Vec<AudioAppEntry>,
    pub cam_active: bool,
    pub mic_active: bool,
    pub cam_app: Option<String>,
    pub mic_app: Option<String>,
    pub bluetooth_summary: String,
    pub unread_notifications: u32,
    pub streak_days: u32,
    pub next_prayer: String,
    pub prayer_schedule: PrayerSchedule,
    pub next_holiday: String,
    pub cpu_pct: u8,
    pub ram_pct: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ai_tokens_today: u64,
    pub claude_tokens_today: u64,
    pub codex_tokens_today: u64,
    pub ai_est_cost_usd: f64,
    pub codex_limit_pct: Option<u8>,
    pub downloads: Vec<DownloadStatusItem>,
    pub wellness: WellnessState,
    pub shelf: FileShelf,
    pub clipboard: ClipboardVault,
    pub blink_phase: f32,
    // --- State lengkap Focus Guard + Screen Time + Streak + Kutipan ---
    pub guard: GuardDoc,
    pub guard_alert: Option<GuardAlert>,
    pub guard_lock_remaining_secs: u64,
    pub guard_quote_offset: usize,
    pub daily_quote: DailyQuote,
    pub breathing_active: bool,
    pub breathing_phase_sec: u8,
    pub screen_time: Option<ScreenTimeDay>,
    // --- Catatan + Keuangan + Teleprompter + Musik Lirik ---
    pub notes: NotesVault,
    pub finance: FinanceLedger,
    pub prompter: PrompterState,
    pub music_show_lyrics: bool,
    pub music_dismissed_key: Option<String>,
    pub lyrics_lines: Vec<LyricLine>,
    pub lyrics_status: LyricsLoadStatus,
    pub lyrics_offset_ms: i32,
    pub lyrics_song_key: String,
    pub floating_lyrics_open: bool,
    pub master_volume_pct: u8,
    pub brightness_pct: u8,
    // --- Fase 2 & 3: Utilitas, LAN QR, AI BYOK, Launcher, Dock, Standby, Widget, HUD ---
    pub lan_transfer_active: bool,
    pub lan_transfer_url: String,
    pub lan_qr: Option<QrMatrix>,
    pub lan_received_count: usize,
    pub last_ocr_text: String,
    pub last_picked_color_hex: String,
    pub ai_key_configured: bool,
    pub ai_reply_preview: String,
    pub wa_incoming_caller: Option<String>,
    pub status_toast: Option<String>,
    pub launcher_apps: Vec<LauncherAppItem>,
    pub dock_items: Vec<DockAppItem>,
    pub dock_hover_x: Option<f32>,
    pub standby_open: bool,
    pub system_sub_tab: usize,
    pub files_sub_tab: usize,
    pub files_right_tab: usize,
    pub shelf_page: usize,
    pub clipboard_page: usize,
    pub agenda_sub_tab: usize,
    // --- Flagship v2.1 ---
    pub inline_input: Option<InlineInputState>,
    pub launchpad_open: bool,
    pub launchpad_query: String,
    pub launchpad_selected: usize,
    pub voice_memo_recording: bool,
    pub voice_memo_secs: u32,
    pub last_voice_memo: String,
    pub active_window_app: String,
    pub active_window_title: String,
    pub media_art: Option<Arc<BgraBitmap>>,
    pub calendar_events: Vec<CalendarEvent>,
    pub last_picked_rgb: (u8, u8, u8),
    // --- Anti-Porn, Daftar Blokir Settings, Launcher Kustom, & Windows Pro Suite (v2.2) ---
    pub guard_list_filter: usize,
    pub guard_list_page: usize,
    pub guard_search_query: String,
    pub settings_guard_input: String,
    pub settings_input_focus: Option<SettingsInlineFocus>,
    pub settings_general_subtab: usize,
    pub settings_utilities_subtab: usize,
    pub settings_launcher_page: usize,
    pub settings_pro_subtab: usize,
    pub launcher_page: usize,
    pub active_window_menus: Vec<String>,
    pub cc_flyout_open: bool,
    pub dock_stack_open: Option<DockStackKind>,
    pub dock_preview_item: Option<usize>,
    pub dock_downloads_entries: Vec<DownloadStackEntry>,
    pub recycle_bin_stats: RecycleBinStats,
    pub browser_profiles: Vec<BrowserProfileBadge>,
    pub widget_photo: Option<Arc<BgraBitmap>>,
    pub caps_lock_on: bool,
    pub caps_lock_hud_ticks: u8,
    pub drop_tray_armed: bool,
    pub companion: CompanionState,
    // --- Pusat Notifikasi Windows Nyata (wpndatabase.db) ---
    pub notif_center: NotificationCenterState,
    // --- Animasi Idle Hasil Bedah Aya Notch ---
    pub intro_hello: IntroHelloState,
    pub center_eyes: AmbientCenterEyesState,
    pub tactile: TactileCapsuleState,
    pub periodic_peek: PeriodicPeekState,
    pub lyric_slide: LyricSlideState,
    // --- Fitur Aya Notch Pro (Color Pro recent, Task Focus, Inline Prompter) ---
    pub recent_picked_colors: Vec<String>,
    pub active_focus_task: Option<String>,
    pub inline_prompter_view: bool,
    // --- Auto-Idle Bloom Morph & Envelope Beat Equalizer Glass Island ---
    pub idle_bloom_active: bool,
    pub idle_bloom_spring: Spring1D,
    pub bloom_beat_level: f32,
    pub bloom_beat_alpha: f32,
    bloom_pulse: BloomPulse,
    last_bloom_media_key: String,
    last_bloom_notes_sig: u64,
    last_bloom_unread: u32,
}

impl ShellState {
    /// Mode pratinjau kaya deterministik (digunakan untuk Headless Visual QA 28 PNG & unit test).
    pub fn new(mut settings: Settings) -> Self {
        settings.sanitize();
        let active_page = settings.last_page;
        let demo_date = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap_or(NaiveDate::MIN);
        let prayer_schedule =
            calculate_kemenag(demo_date, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS);
        let mut wellness = WellnessState::default();
        wellness.rollover_day(demo_date);
        wellness.pomodoro_sessions_today = 3;
        wellness.streak_days = 14;
        wellness.water_ml_today = 1_250;
        wellness.eye20_remaining_secs = 14 * 60;
        Self {
            settings,
            expanded: false,
            expand_spring: Spring1D::new(0.0),
            drag: DragDodgeController::new(),
            active_page,
            settings_open: false,
            settings_tab: 1, // Default langsung ke tab Tampilan
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            hovered_action: None,
            hover_anim_t: 1.0,
            last_hovered_action: None,
            focus_sub_tab: 0,
            tools_filter: 0,
            music_show_mixer: false,
            quiet_mode: false,
            live_clock: "21:35".to_string(),
            live_date: "Selasa, 8 Des".to_string(),
            battery_pct: 94,
            battery_charging: true,
            weather_temp_c: 27,
            weather_desc: "Cerah Berawan".to_string(),
            music_playing: true,
            music_title: "Langit di Balik Jendela".to_string(),
            music_artist: "Ruang Selatan".to_string(),
            music_source: "Spotify".to_string(),
            music_progress: 0.42,
            music_position_ms: 74_000,
            music_duration_ms: 236_000,
            beat_level: 0.35,
            audio_apps: vec![
                AudioAppEntry {
                    pid: 1001,
                    name: "Spotify".to_string(),
                    volume: 0.85,
                    muted: false,
                    peak: 0.42,
                },
                AudioAppEntry {
                    pid: 1002,
                    name: "Browser".to_string(),
                    volume: 0.60,
                    muted: false,
                    peak: 0.15,
                },
            ],
            cam_active: false,
            mic_active: true,
            cam_app: None,
            mic_app: Some("Microphone".to_string()),
            bluetooth_summary: "Audio Bluetooth siap".to_string(),
            unread_notifications: 2,
            streak_days: 14,
            next_prayer: "Subuh 04:12".to_string(),
            prayer_schedule,
            next_holiday: format_next_holiday(demo_date),
            cpu_pct: 12,
            ram_pct: 46,
            ram_used_gb: 7.4,
            ram_total_gb: 16.0,
            ai_tokens_today: 184_200,
            claude_tokens_today: 112_000,
            codex_tokens_today: 72_200,
            ai_est_cost_usd: 1.85,
            codex_limit_pct: Some(24),
            downloads: Vec::new(),
            wellness,
            shelf: FileShelf::default(),
            clipboard: ClipboardVault::default(),
            blink_phase: 0.0,
            guard: {
                let mut g = GuardDoc::new(1_765_000_000_000, "2026-12-08");
                g.start_at = 1_765_000_000_000 - 14 * 86_400_000;
                g.best_days = 14;
                g.resisted_today = 2;
                g.resisted_total = 12;
                g.blocker.enabled = true;
                g.blocker.domains = vec!["distraksi.test".to_string()];
                g.sync_time(1_765_000_000_000, "2026-12-08");
                g
            },
            guard_alert: None,
            guard_lock_remaining_secs: 0,
            guard_quote_offset: 0,
            daily_quote: pick_daily_quote(demo_date, 0),
            breathing_active: false,
            breathing_phase_sec: 0,
            screen_time: None,
            notes: NotesVault::default(),
            finance: FinanceLedger::default(),
            prompter: PrompterState::default(),
            music_show_lyrics: false,
            music_dismissed_key: None,
            lyrics_lines: vec![
                LyricLine { at_ms: 0, text: "Langit senja di balik jendela...".to_string() },
                LyricLine { at_ms: 60_000, text: "Menjaga tenang di tengah ramai kota".to_string() },
            ],
            lyrics_status: LyricsLoadStatus::Synced,
            lyrics_offset_ms: 0,
            lyrics_song_key: "Lofi Coding Session|Antigravity Radio".to_string(),
            floating_lyrics_open: false,
            master_volume_pct: 72,
            brightness_pct: 80,
            lan_transfer_active: false,
            lan_transfer_url: "http://192.168.1.10:8731/u/demo01".to_string(),
            lan_qr: encode_qr("http://192.168.1.10:8731/u/demo01"),
            lan_received_count: 0,
            last_ocr_text: String::new(),
            last_picked_color_hex: "#0A84FF".to_string(),
            ai_key_configured: false,
            ai_reply_preview: "Tempel API Key Gemini di clipboard untuk aktifkan Tanya AI (BYOK).".to_string(),
            wa_incoming_caller: None,
            status_toast: None,
            launcher_apps: vec![
                LauncherAppItem { name: "Notepad".to_string(), path: "notepad.exe".to_string(), icon: None },
                LauncherAppItem { name: "Calculator".to_string(), path: "calc.exe".to_string(), icon: None },
                LauncherAppItem { name: "Explorer".to_string(), path: "explorer.exe".to_string(), icon: None },
                LauncherAppItem { name: "Terminal".to_string(), path: "wt.exe".to_string(), icon: None },
                LauncherAppItem { name: "Paint".to_string(), path: "mspaint.exe".to_string(), icon: None },
                LauncherAppItem { name: "Settings".to_string(), path: "ms-settings:".to_string(), icon: None },
            ],
            dock_items: vec![
                DockAppItem { id: "explorer".into(), name: "Explorer".into(), target: "explorer.exe".into(), hwnd: 0, running: true, pinned: true, accent_hex: 0x0A84FF, icon: None },
                DockAppItem { id: "terminal".into(), name: "Terminal".into(), target: "wt.exe".into(), hwnd: 0, running: true, pinned: true, accent_hex: 0x30D158, icon: None },
                DockAppItem { id: "notepad".into(), name: "Catatan".into(), target: "notepad.exe".into(), hwnd: 0, running: false, pinned: true, accent_hex: 0xFF9F0A, icon: None },
                DockAppItem { id: "calc".into(), name: "Kalkulator".into(), target: "calc.exe".into(), hwnd: 0, running: false, pinned: true, accent_hex: 0xBF5AF2, icon: None },
            ],
            dock_hover_x: None,
            standby_open: false,
            system_sub_tab: 0,
            files_sub_tab: 0,
            files_right_tab: 0,
            shelf_page: 0,
            clipboard_page: 0,
            agenda_sub_tab: 0,
            inline_input: None,
            launchpad_open: false,
            launchpad_query: String::new(),
            launchpad_selected: 0,
            voice_memo_recording: false,
            voice_memo_secs: 0,
            last_voice_memo: String::new(),
            active_window_app: "MacBook Notch".to_string(),
            active_window_title: "Desktop Workspace".to_string(),
            media_art: None,
            calendar_events: vec![CalendarEvent {
                date: demo_date,
                time_hm: Some("10:00".to_string()),
                summary: "Review Produk Mingguan".to_string(),
            }],
            last_picked_rgb: (10, 132, 255),
            guard_list_filter: 2,
            guard_list_page: 0,
            guard_search_query: String::new(),
            settings_guard_input: String::new(),
            settings_input_focus: None,
            settings_general_subtab: 0,
            settings_utilities_subtab: 0,
            settings_launcher_page: 0,
            settings_pro_subtab: 0,
            launcher_page: 0,
            active_window_menus: vec!["File".into(), "Edit".into(), "View".into(), "Help".into()],
            cc_flyout_open: false,
            dock_stack_open: None,
            dock_preview_item: None,
            dock_downloads_entries: vec![
                DownloadStackEntry {
                    name: "Laporan-Desain-2026.pdf".into(),
                    path: "Laporan-Desain-2026.pdf".into(),
                    size_bytes: 2_450_000,
                },
                DownloadStackEntry {
                    name: "Aset-Presentasi.zip".into(),
                    path: "Aset-Presentasi.zip".into(),
                    size_bytes: 18_200_000,
                },
            ],
            recycle_bin_stats: RecycleBinStats {
                item_count: 14,
                total_bytes: 42_800_000,
            },
            browser_profiles: vec![BrowserProfileBadge {
                browser: "Chrome".into(),
                profile_name: "Kerja".into(),
            }],
            widget_photo: None,
            caps_lock_on: false,
            caps_lock_hud_ticks: 0,
            drop_tray_armed: false,
            companion: CompanionState::default(),
            notif_center: NotificationCenterState::default(),
            intro_hello: IntroHelloState::default(),
            center_eyes: AmbientCenterEyesState::default(),
            tactile: TactileCapsuleState::default(),
            periodic_peek: PeriodicPeekState::default(),
            lyric_slide: LyricSlideState::default(),
            recent_picked_colors: vec![
                "#004FF5".to_string(),
                "#30D158".to_string(),
                "#FF9F0A".to_string(),
                "#BF5AF2".to_string(),
                "#FF453A".to_string(),
            ],
            active_focus_task: None,
            inline_prompter_view: false,
            idle_bloom_active: false,
            idle_bloom_spring: Spring1D::new(0.0),
            bloom_beat_level: 0.35,
            bloom_beat_alpha: 0.55,
            bloom_pulse: BloomPulse::default(),
            last_bloom_media_key: String::new(),
            last_bloom_notes_sig: 0,
            last_bloom_unread: 2,
        }
    }

    /// Mode produksi live: 0 data demo palsu; semua nilai berasal dari jam lokal, disk persisten, & `notch_sensors`.
    pub fn new_live(
        mut settings: Settings,
        mut wellness: WellnessState,
        shelf: FileShelf,
        now: DateTime<Local>,
    ) -> Self {
        settings.sanitize();
        let today = now.date_naive();
        wellness.rollover_day(today);
        let prayer_schedule =
            calculate_kemenag(today, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS);
        let next_prayer = prayer_schedule.format_next(now.time());
        let active_page = settings.last_page;
        let streak_days = wellness.streak_days;
        let mut intro_hello = IntroHelloState::default();
        if settings.show_startup_greeting && !settings.reduced_motion {
            intro_hello.start();
        }
        let companion = CompanionState::new(
            false,
            now.time(),
            settings.language,
        );
        Self {
            settings,
            expanded: false,
            expand_spring: Spring1D::new(0.0),
            drag: DragDodgeController::new(),
            active_page,
            settings_open: false,
            settings_tab: 1,
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            hovered_action: None,
            hover_anim_t: 1.0,
            last_hovered_action: None,
            focus_sub_tab: 0,
            tools_filter: 0,
            music_show_mixer: false,
            quiet_mode: false,
            live_clock: now.format("%H:%M").to_string(),
            live_date: format_indonesian_short_date(today),
            battery_pct: 100,
            battery_charging: true,
            weather_temp_c: 28,
            weather_desc: "Jakarta · Offline".to_string(),
            music_playing: false,
            music_title: "Tidak ada media aktif".to_string(),
            music_artist: "Putar Spotify / Browser".to_string(),
            music_source: String::new(),
            music_progress: 0.0,
            music_position_ms: 0,
            music_duration_ms: 0,
            beat_level: 0.0,
            audio_apps: Vec::new(),
            cam_active: false,
            mic_active: false,
            cam_app: None,
            mic_app: None,
            bluetooth_summary: "Menunggu perangkat BT".to_string(),
            unread_notifications: 0,
            streak_days,
            next_prayer,
            prayer_schedule,
            next_holiday: format_next_holiday(today),
            cpu_pct: 0,
            ram_pct: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            ai_tokens_today: 0,
            claude_tokens_today: 0,
            codex_tokens_today: 0,
            ai_est_cost_usd: 0.0,
            codex_limit_pct: None,
            downloads: Vec::new(),
            wellness,
            shelf,
            clipboard: ClipboardVault::default(),
            blink_phase: 0.0,
            guard: GuardDoc::load_or_default(
                &GuardDoc::default_path(),
                now_ms(),
                &today.format("%Y-%m-%d").to_string(),
            ),
            guard_alert: None,
            guard_lock_remaining_secs: 0,
            guard_quote_offset: 0,
            daily_quote: pick_daily_quote(today, 0),
            breathing_active: false,
            breathing_phase_sec: 0,
            screen_time: None,
            notes: NotesVault::load_or_default(&NotesVault::default_path()),
            finance: FinanceLedger::load_or_default(&FinanceLedger::default_path()),
            prompter: PrompterState::load_or_default(&PrompterState::default_path()),
            music_show_lyrics: false,
            music_dismissed_key: None,
            lyrics_lines: Vec::new(),
            lyrics_status: LyricsLoadStatus::Idle,
            lyrics_offset_ms: 0,
            lyrics_song_key: String::new(),
            floating_lyrics_open: false,
            master_volume_pct: 70,
            brightness_pct: 80,
            lan_transfer_active: false,
            lan_transfer_url: String::new(),
            lan_qr: None,
            lan_received_count: 0,
            last_ocr_text: String::new(),
            last_picked_color_hex: "#0A84FF".to_string(),
            ai_key_configured: false,
            ai_reply_preview: String::new(),
            wa_incoming_caller: None,
            status_toast: None,
            launcher_apps: Vec::new(),
            dock_items: Vec::new(),
            dock_hover_x: None,
            standby_open: false,
            system_sub_tab: 0,
            files_sub_tab: 0,
            files_right_tab: 0,
            shelf_page: 0,
            clipboard_page: 0,
            agenda_sub_tab: 0,
            inline_input: None,
            launchpad_open: false,
            launchpad_query: String::new(),
            launchpad_selected: 0,
            voice_memo_recording: false,
            voice_memo_secs: 0,
            last_voice_memo: String::new(),
            active_window_app: "Desktop".to_string(),
            active_window_title: String::new(),
            media_art: None,
            calendar_events: load_local_ics(&default_ics_path()),
            last_picked_rgb: (10, 132, 255),
            guard_list_filter: 0,
            guard_list_page: 0,
            guard_search_query: String::new(),
            settings_guard_input: String::new(),
            settings_input_focus: None,
            settings_general_subtab: 0,
            settings_utilities_subtab: 0,
            settings_launcher_page: 0,
            settings_pro_subtab: 0,
            launcher_page: 0,
            active_window_menus: Vec::new(),
            cc_flyout_open: false,
            dock_stack_open: None,
            dock_preview_item: None,
            dock_downloads_entries: Vec::new(),
            recycle_bin_stats: RecycleBinStats::default(),
            browser_profiles: Vec::new(),
            widget_photo: None,
            caps_lock_on: false,
            caps_lock_hud_ticks: 0,
            drop_tray_armed: false,
            companion,
            notif_center: NotificationCenterState::default(),
            intro_hello,
            center_eyes: AmbientCenterEyesState::default(),
            tactile: TactileCapsuleState::default(),
            periodic_peek: PeriodicPeekState::default(),
            lyric_slide: LyricSlideState::default(),
            recent_picked_colors: vec!["#0A84FF".to_string()],
            active_focus_task: None,
            inline_prompter_view: false,
            idle_bloom_active: false,
            idle_bloom_spring: Spring1D::new(0.0),
            bloom_beat_level: 0.0,
            bloom_beat_alpha: 0.0,
            bloom_pulse: BloomPulse::default(),
            last_bloom_media_key: String::new(),
            last_bloom_notes_sig: 0,
            last_bloom_unread: 0,
        }
    }

    /// Sinkronisasi jam, tanggal lokal, jadwal salat offline Kemenag, dan hari libur terdekat.
    pub fn sync_datetime(&mut self, date: NaiveDate, time: NaiveTime) -> bool {
        let new_clock = format!("{:02}:{:02}", time.hour(), time.minute());
        let new_date = format_indonesian_short_date(date);
        let rolled = self.wellness.rollover_day(date);
        if rolled {
            self.prayer_schedule =
                calculate_kemenag(date, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS);
            self.next_holiday = format_next_holiday(date);
        }
        let new_prayer = self.prayer_schedule.format_next(time);
        let changed = rolled
            || new_clock != self.live_clock
            || new_date != self.live_date
            || new_prayer != self.next_prayer;
        self.live_clock = new_clock;
        self.live_date = new_date;
        self.next_prayer = new_prayer;
        self.streak_days = self.wellness.streak_days;
        changed
    }

    /// Evaluasi 1-detik untuk Idle Companion sadar 5 kondisi lapangan & 5 filter notif.
    #[allow(clippy::too_many_arguments)]
    pub fn tick_companion_second(
        &mut self,
        date: NaiveDate,
        time: NaiveTime,
        user_idle_secs: u32,
        input_active_this_sec: bool,
        pomodoro_focus_just_completed: bool,
        eye20_just_triggered: bool,
    ) -> bool {
        let ctx = CompanionTickCtx {
            date,
            time,
            schedule: self.prayer_schedule,
            language: self.settings.language,
            expanded: self.expanded,
            dragging_or_holding: !self.drag.can_expand_menu(),
            music_playing: self.music_playing,
            music_title: &self.music_title,
            cam_active: self.cam_active,
            mic_active: self.mic_active,
            user_idle_secs,
            input_active_this_sec,
            quiet_mode: self.quiet_mode,
            idle_anim_enabled: self.settings.show_idle_blink,
            prayer_reminder_enabled: self.settings.prayer_reminder_enabled,
            notif_greeting_enabled: self.settings.notif_greeting_enabled,
            notif_typing_care_enabled: self.settings.notif_typing_care_enabled,
            notif_music_enabled: self.settings.notif_music_enabled,
            notif_wellness_battery_enabled: self.settings.notif_wellness_battery_enabled,
            battery_pct: self.battery_pct,
            battery_charging: self.battery_charging,
            water_pct: self.wellness.water_pct(),
            eye20_just_triggered,
            pomodoro_focus_just_completed,
        };
        let woke = self.companion.tick_second(ctx);
        self.blink_phase = 1.0 - self.companion.blink_openness;
        let bloom_changed = self.evaluate_idle_bloom_second(user_idle_secs, input_active_this_sec);
        let shape = self.settings.effective_shape();
        let can_peek = !self.expanded
            && self.drag.can_expand_menu()
            && !self.companion.is_speaking()
            && !self.intro_hello.active
            && self.settings.show_idle_blink
            && !self.settings.reduced_motion;
        let is_thin = shape == NotchShape::ThinNotch && !self.idle_bloom_active;
        let is_minimal_quiet =
            shape == NotchShape::Minimal && !self.music_playing && self.bloom_beat_level < 0.08;
        let peek_changed = self
            .periodic_peek
            .tick_second(is_thin, is_minimal_quiet, can_peek);
        let can_center_eyes = can_peek
            && !self.idle_bloom_active
            && !self.music_playing
            && !self.cam_active
            && !self.mic_active
            && shape != NotchShape::Minimal
            && shape != NotchShape::DualNotch;
        let eyes_woke = self
            .center_eyes
            .tick_cooldown_second(can_center_eyes, self.settings.reduced_motion);
        woke || bloom_changed || peek_changed || eyes_woke
    }

    /// Menerima batch notifikasi Toast Windows nyata dari `wpndatabase.db` (`notch_sensors`).
    /// Mengembalikan `true` jika ada perubahan state/popup yang perlu segera dirender ulang.
    pub fn on_windows_notifications(
        &mut self,
        items: Vec<WindowsNotificationItem>,
        is_initial_backlog: bool,
    ) -> bool {
        let prev_len = self.notif_center.items.len();
        let prev_unread = self.unread_notifications;
        let newly = self.notif_center.ingest_batch(items, is_initial_backlog);
        self.unread_notifications = self.notif_center.unread_count();
        self.last_bloom_unread = self.unread_notifications;

        if !is_initial_backlog && !newly.is_empty() {
            self.wake_from_idle_bloom();
            self.center_eyes.cancel();
            self.periodic_peek.cancel();
            for item in &newly {
                if is_whatsapp_call_notification(
                    &item.app_id,
                    &item.app_name,
                    &item.title,
                    &item.body,
                ) {
                    self.wa_incoming_caller = Some(item.title.clone());
                }
            }
            if let Some(newest) = newly.last() {
                if !self.quiet_mode && self.settings.notif_windows_enabled {
                    self.companion.trigger_windows_notif_with_brand(
                        &newest.app_name,
                        &newest.app_id,
                        &newest.title,
                        &newest.body,
                    );
                }
            }
            return true;
        }
        self.notif_center.items.len() != prev_len || self.unread_notifications != prev_unread
    }

    /// Mencatat warna HEX hasil Color Picker ke riwayat 6 warna terakhir (Color Picker Pro).
    pub fn record_picked_color(&mut self, hex: &str) {
        let norm = hex.trim().to_uppercase();
        if norm.len() == 7 && norm.starts_with('#') {
            self.last_picked_color_hex = norm.clone();
            self.recent_picked_colors.retain(|c| c != &norm);
            self.recent_picked_colors.insert(0, norm);
            self.recent_picked_colors.truncate(6);
        }
    }

    /// Memicu partikel selebrasi + recoil elastis saat file dijatuhkan ke Notch.
    pub fn on_files_dropped_feedback(&mut self) {
        self.tactile.trigger_drop_burst();
    }

    /// Apakah mode visual Garis Cahaya Bloom hijau sedang tampil (baik manual `Minimal` maupun Auto-Idle Bloom).
    pub fn is_bloom_visual_active(&self) -> bool {
        self.settings.effective_shape() == NotchShape::Minimal
            || self.idle_bloom_active
            || self.idle_bloom_spring.value > 0.02
    }

    fn current_bloom_media_key(&self) -> String {
        if self.music_playing {
            format!("1|{}|{}", self.music_title.trim(), self.music_artist.trim())
        } else {
            "0".to_string()
        }
    }

    fn current_notes_sig(&self) -> u64 {
        let mut h = (self.notes.notes.len() as u64).wrapping_mul(31)
            ^ (self.notes.active_idx as u64).wrapping_mul(17);
        for n in &self.notes.notes {
            h = h.rotate_left(7)
                ^ n.updated_at
                ^ ((n.tasks.len() as u64) << 3)
                ^ u64::from(n.pinned_sticky);
            for t in &n.tasks {
                h = h.rotate_left(5) ^ (t.text.len() as u64) ^ u64::from(t.done);
            }
        }
        h
    }

    /// Membangunkan notch dari mode Auto-Idle Bloom kembali menjadi kapsul Notch penuh dengan animasi mulus.
    pub fn wake_from_idle_bloom(&mut self) -> bool {
        let was_bloom = self.idle_bloom_active || self.idle_bloom_spring.target > 0.5;
        self.idle_bloom_active = false;
        self.idle_bloom_spring.set_target(0.0);
        was_bloom
    }

    /// Evaluasi 1-detik Auto-Idle Bloom: setelah diam `idle_bloom_delay_secs`, kapsul idle morph menjadi
    /// garis cahaya bloom hijau; langsung bangun kembali menjadi Notch jika ada lagu baru diputar,
    /// catatan berubah, pengingat/notif muncul, atau interaksi apa pun.
    pub fn evaluate_idle_bloom_second(
        &mut self,
        user_idle_secs: u32,
        input_active_this_sec: bool,
    ) -> bool {
        let manual_minimal = self.settings.effective_shape() == NotchShape::Minimal;
        let delay = self.settings.idle_bloom_delay_secs;
        let has_event_block = input_active_this_sec
            || self.expanded
            || !self.drag.can_expand_menu()
            || self.companion.is_speaking()
            || self.guard_alert.is_some()
            || self.caps_lock_hud_ticks > 0
            || self.wa_incoming_caller.is_some()
            || self.voice_memo_recording
            || self.inline_input.is_some();

        if manual_minimal || delay == 0 || has_event_block {
            return self.wake_from_idle_bloom();
        }

        let media_key = self.current_bloom_media_key();
        let notes_sig = self.current_notes_sig();

        if self.idle_bloom_active {
            // Lagu baru diputar / judul lagu berganti -> langsung bangun jadi Notch!
            let new_song = self.music_playing && media_key != self.last_bloom_media_key;
            let notes_changed = notes_sig != self.last_bloom_notes_sig;
            let notif_arrived = self.unread_notifications > self.last_bloom_unread;
            if new_song || notes_changed || notif_arrived {
                self.last_bloom_media_key = media_key;
                self.last_bloom_notes_sig = notes_sig;
                self.last_bloom_unread = self.unread_notifications;
                return self.wake_from_idle_bloom();
            }
            if !self.music_playing {
                self.last_bloom_media_key = media_key;
            }
            return false;
        }

        if user_idle_secs >= delay {
            self.idle_bloom_active = true;
            self.idle_bloom_spring.set_target(1.0);
            self.last_bloom_media_key = media_key;
            self.last_bloom_notes_sig = notes_sig;
            self.last_bloom_unread = self.unread_notifications;
            return true;
        }
        false
    }

    /// Memajukan envelope Garis Bloom memakai `BloomPulse` identik Glass Island (bass + onset beat flash + energi pita lebar).
    pub fn step_bloom_pulse(&mut self, sample: MediaBeatSample, dt_ms: u32) -> bool {
        let dt_s = (dt_ms as f32 / 1000.0).clamp(0.004, 0.12);
        let prev_reach = self.bloom_beat_level;
        let prev_alpha = self.bloom_beat_alpha;
        let metrics = self.bloom_pulse.step(sample, dt_s);
        self.bloom_beat_level = metrics.reach;
        self.bloom_beat_alpha = metrics.alpha;
        (self.bloom_beat_level - prev_reach).abs() > 0.002
            || (self.bloom_beat_alpha - prev_alpha).abs() > 0.002
    }

    /// Adapter fallback saat hanya tersedia satu sinyal peak mentah (`0.0..=1.0`).
    pub fn step_bloom_beat(&mut self, raw_peak: f32, dt_ms: u32) -> bool {
        let p = raw_peak.clamp(0.0, 1.0);
        let beat = p > 0.72 && p - self.bloom_beat_alpha > 0.18;
        self.step_bloom_pulse(
            MediaBeatSample {
                level: p,
                beat,
                energy: p,
            },
            dt_ms,
        )
    }

    pub fn set_expanded(&mut self, open: bool) {
        if open && !self.drag.can_expand_menu() {
            return;
        }
        if open {
            self.wake_from_idle_bloom();
            self.intro_hello.cancel();
            self.center_eyes.cancel();
            self.periodic_peek.cancel();
        }
        self.expanded = open;
        self.expand_spring.set_target(if open { 1.0 } else { 0.0 });
    }

    /// Jeda hover-intent (ms) sebelum kursor membuka menu secara otomatis.
    /// Saat `drag_aside_enabled=true`, jeda 180 ms memberi ruang alami untuk mulai menarik
    /// kapsul tanpa terpotong ekspansi instan, sementara klik/tap tetap membuka seketika.
    pub fn hover_expand_delay_ms(&self) -> Option<u32> {
        if self.settings.click_to_open || self.expanded || !self.drag.can_expand_menu() {
            return None;
        }
        if self.settings.drag_aside_enabled {
            Some(180)
        } else {
            Some(60)
        }
    }

    pub fn on_hover_enter(&mut self) {
        self.tactile.set_hovered(true);
        if !self.settings.click_to_open && self.drag.can_expand_menu() {
            self.set_expanded(true);
        }
    }

    pub fn on_hover_intent_ready(&mut self) {
        if !self.settings.click_to_open && !self.expanded && self.drag.can_expand_menu() {
            self.set_expanded(true);
        }
    }

    /// Otomatis menutup panel saat kursor meninggalkan area notch (termasuk saat `click_to_open=true`),
    /// kecuali bila sedang disematkan (`pinned`), mengetik input inline, atau menampilkan peringatan Focus Guard.
    pub fn on_hover_leave(&mut self) {
        self.tactile.set_hovered(false);
        if self.expanded
            && !self.settings.pinned
            && !self.drag.is_dragging()
            && self.inline_input.is_none()
            && self.guard_alert.is_none()
        {
            self.drop_tray_armed = false;
            self.set_expanded(false);
        }
    }

    /// Membuka Rak File (Drop Tray) secara otomatis saat pengguna menyeret file OLE (`CF_HDROP`)
    /// menyentuh kapsul/bar/garis notch. Dilarang memotong Drag-Aside (`Dragging`/`Holding`/`Returning`).
    pub fn on_external_file_drag_approach(&mut self) -> bool {
        if self.expanded || !self.drag.can_expand_menu() {
            return false;
        }
        self.active_page = NotchPage::Files;
        self.files_sub_tab = 0;
        self.drop_tray_armed = true;
        self.set_expanded(true);
        true
    }

    /// Menutup kembali Rak File jika seretan file OLE dibatalkan keluar dari area notch.
    pub fn on_external_file_drag_leave(&mut self) -> bool {
        if !self.drop_tray_armed {
            return false;
        }
        self.drop_tray_armed = false;
        if self.expanded && !self.settings.pinned {
            self.set_expanded(false);
        }
        true
    }

    /// Menutup panel saat pengguna mengklik/mengetuk di luar area notch.
    pub fn on_outside_click(&mut self) {
        if self.expanded
            && !self.settings.pinned
            && !self.drag.is_dragging()
            && self.inline_input.is_none()
            && self.guard_alert.is_none()
        {
            self.drop_tray_armed = false;
            self.set_expanded(false);
        }
    }

    pub fn cycle_page(&mut self, delta: i32) {
        let pages = if self.settings.visible_pages.is_empty() {
            &NotchPage::ALL[..]
        } else {
            &self.settings.visible_pages[..]
        };
        if pages.is_empty() {
            return;
        }
        let cur = pages
            .iter()
            .position(|&p| p == self.active_page)
            .unwrap_or(0) as i32;
        let len = pages.len() as i32;
        let next = (cur + delta).rem_euclid(len) as usize;
        self.active_page = pages[next];
        self.settings.last_page = self.active_page;
        self.set_expanded(true);
    }

    pub fn on_idle_pointer_down(&mut self, screen_x: f32, screen_y: f32) {
        self.wake_from_idle_bloom();
        self.intro_hello.cancel();
        self.center_eyes.cancel();
        self.periodic_peek.cancel();
        if !self.expanded {
            self.tactile.set_pressed(true);
            self.drag
                .pointer_down(screen_x, screen_y, self.settings.drag_aside_enabled);
        }
    }

    pub fn on_idle_pointer_move(
        &mut self,
        screen_x: f32,
        screen_y: f32,
        home_rect: RectF,
        work_area: RectF,
    ) -> bool {
        let is_drag = self
            .drag
            .pointer_move(screen_x, screen_y, home_rect, work_area);
        if is_drag && self.expanded {
            // Memastikan menu tidak pernah terbuka saat drag dimulai
            self.expanded = false;
            self.expand_spring.set_target(0.0);
        }
        is_drag
    }

    pub fn on_idle_pointer_up(&mut self) -> ReleaseOutcome {
        self.tactile.set_pressed(false);
        let outcome = self.drag.pointer_up(self.settings.drag_return_delay_ms);
        if outcome == ReleaseOutcome::CleanClick {
            if let Some(target_page) = self.companion.dismiss_speech() {
                self.active_page = target_page;
                self.settings.last_page = target_page;
            }
            self.set_expanded(!self.expanded);
        }
        outcome
    }

    /// Menjalankan satu aksi UI; mengembalikan `true` jika `settings.json` perlu disimpan.
    pub fn dispatch(&mut self, action: UiAction) -> bool {
        if !matches!(action, UiAction::PreviewIdleBloom) {
            self.wake_from_idle_bloom();
        }
        match action {
            UiAction::SelectPage(page) => {
                self.active_page = page;
                self.settings.last_page = page;
                self.set_expanded(true);
                true
            }
            UiAction::PrevPage => {
                self.cycle_page(-1);
                true
            }
            UiAction::NextPage => {
                self.cycle_page(1);
                true
            }
            UiAction::ToggleHideToLine => {
                let hidden = self.settings.toggle_hide_to_line();
                self.drag.reset_home();
                if hidden {
                    self.settings.pinned = false;
                    self.expanded = false;
                    self.expand_spring.set_target(0.0);
                }
                true
            }
            UiAction::TogglePin => {
                self.settings.pinned = !self.settings.pinned;
                if self.settings.pinned {
                    self.set_expanded(true);
                }
                true
            }
            UiAction::ToggleNookWide => {
                self.settings.nook_wide = !self.settings.nook_wide;
                if self.settings.nook_wide {
                    self.active_page = NotchPage::Home;
                    self.settings.last_page = NotchPage::Home;
                }
                self.set_expanded(true);
                true
            }
            UiAction::ToggleNavStyle => {
                self.settings.nav_style = match self.settings.nav_style {
                    NavBarStyle::Icons => NavBarStyle::Dots,
                    NavBarStyle::Dots => NavBarStyle::Icons,
                };
                true
            }
            UiAction::OpenSettings => {
                self.settings_open = true;
                false
            }
            UiAction::OpenPalette => {
                self.palette_open = true;
                self.palette_query.clear();
                self.palette_selected = 0;
                false
            }
            UiAction::ClosePalette => {
                self.palette_open = false;
                false
            }
            UiAction::CollapseNotch => {
                self.settings.pinned = false;
                self.set_expanded(false);
                false
            }
            UiAction::SetShape(shape) => {
                self.settings.shape = shape;
                self.settings.hidden_to_line = matches!(shape, NotchShape::Minimal);
                self.drag.reset_home();
                true
            }
            UiAction::SetMaterial(material) => {
                self.settings.material = material;
                true
            }
            UiAction::SetTheme(theme) => {
                self.settings.theme = theme;
                true
            }
            UiAction::SetLanguage(lang) => {
                self.settings.language = lang;
                true
            }
            UiAction::ToggleDragAside => {
                self.settings.drag_aside_enabled = !self.settings.drag_aside_enabled;
                if !self.settings.drag_aside_enabled {
                    self.drag.reset_home();
                }
                true
            }
            UiAction::CycleDragDelay => {
                self.settings.drag_return_delay_ms = match self.settings.drag_return_delay_ms {
                    0..=2_500 => 3_000,
                    2_501..=3_500 => 5_000,
                    3_501..=6_500 => 8_000,
                    _ => 2_000,
                };
                true
            }
            UiAction::ToggleClickToOpen => {
                self.settings.click_to_open = !self.settings.click_to_open;
                true
            }
            UiAction::ToggleFastMotion => {
                self.settings.fast_motion = !self.settings.fast_motion;
                true
            }
            UiAction::SelectSettingsTab(idx) => {
                self.settings_tab = idx.min(6);
                false
            }
            UiAction::SelectFocusSubTab(idx) => {
                self.focus_sub_tab = idx.min(3);
                false
            }
            UiAction::ToggleFilesSubTab => {
                self.files_sub_tab = if self.files_sub_tab == 0 { 1 } else { 0 };
                false
            }
            UiAction::ToggleSystemSubTab => {
                self.system_sub_tab = if self.system_sub_tab == 0 { 1 } else { 0 };
                false
            }
            UiAction::SetPomodoroMinutes(mins) => {
                self.wellness.set_focus_minutes(mins);
                false
            }
            UiAction::SelectToolsFilter(idx) => {
                self.tools_filter = idx.min(4);
                false
            }
            UiAction::ToggleMusicMixer => {
                self.music_show_mixer = !self.music_show_mixer;
                if self.music_show_mixer {
                    self.music_show_lyrics = false;
                }
                false
            }
            UiAction::ToggleLyricsMode => {
                self.music_show_lyrics = !self.music_show_lyrics;
                if self.music_show_lyrics {
                    self.music_show_mixer = false;
                }
                false
            }
            UiAction::ToggleFloatingLyrics => {
                self.floating_lyrics_open = !self.floating_lyrics_open;
                false
            }
            UiAction::MediaDismissCurrent => {
                let key = format!("{}|{}|{}", self.music_source, self.music_title, self.music_artist);
                self.music_dismissed_key = Some(key);
                self.status_toast = Some("Mode musik ditutup untuk lagu ini".to_string());
                false
            }
            UiAction::CycleAmbientSound => {
                self.settings.ambient_sound = self.settings.ambient_sound.next();
                self.status_toast = Some(format!(
                    "Suara fokus: {}",
                    self.settings.ambient_sound.label_id()
                ));
                true
            }
            UiAction::ToggleQuietMode => {
                self.quiet_mode = !self.quiet_mode;
                false
            }
            UiAction::QuickActionMirror => {
                self.active_page = NotchPage::Tools;
                self.tools_filter = 2;
                self.set_expanded(true);
                false
            }
            UiAction::QuickActionDictate => {
                self.active_page = NotchPage::Agenda;
                self.set_expanded(true);
                false
            }
            UiAction::QuickActionFocus => {
                self.active_page = NotchPage::Focus;
                self.set_expanded(true);
                false
            }
            UiAction::QuickActionShelf => {
                self.active_page = NotchPage::Files;
                self.set_expanded(true);
                false
            }
            UiAction::PomodoroToggle => {
                self.wellness.toggle_pomodoro();
                false
            }
            UiAction::PomodoroReset => {
                self.wellness.reset_pomodoro();
                false
            }
            UiAction::StreakCheckIn => {
                let today = Local::now().date_naive();
                self.wellness.checkin_streak(today);
                self.streak_days = self.wellness.streak_days.max(self.guard.current_days(now_ms()) as u32);
                false
            }
            UiAction::StreakNextQuote => {
                self.guard_quote_offset = self.guard_quote_offset.wrapping_add(1);
                self.daily_quote = pick_daily_quote(Local::now().date_naive(), self.guard_quote_offset);
                false
            }
            UiAction::StreakToggleBreathing => {
                self.breathing_active = !self.breathing_active;
                self.breathing_phase_sec = 0;
                false
            }
            UiAction::StreakResisted => {
                let now = now_ms();
                let today = Local::now().format("%Y-%m-%d").to_string();
                self.guard.record_resisted(now, &today);
                self.guard_alert = None;
                self.breathing_active = false;
                self.status_toast = Some("Hebat! Kembali fokus tercatat.".to_string());
                false
            }
            UiAction::StreakRelapse => {
                let now = now_ms();
                self.guard.record_relapse(now);
                self.wellness.streak_days = 0;
                self.streak_days = 0;
                self.status_toast = Some("Streak dimulai ulang — tetap semangat bangkit!".to_string());
                false
            }
            UiAction::GuardToggleEnabled => {
                let now = now_ms();
                let delay = blocker_delay_ms();
                let target = !self.guard.blocker.enabled;
                self.guard.set_enabled(target, now, delay);
                self.status_toast = Some(if target {
                    "Pemblokir situs diaktifkan".to_string()
                } else {
                    "Matikan blokir masuk jeda 10 menit".to_string()
                });
                false
            }
            UiAction::GuardCycleStrictMode => {
                let next = self.guard.blocker.strict_mode.next_cycle();
                self.dispatch(UiAction::GuardSetStrictMode(next))
            }
            UiAction::GuardSetStrictMode(mode) => {
                let now = now_ms();
                let delay = blocker_delay_ms();
                let prev = self.guard.blocker.strict_mode;
                self.guard.set_strict_mode(mode, now, delay);
                self.status_toast = Some(if mode.rank() >= prev.rank() {
                    format!("Ketat Guard: {} (aktif langsung)", mode.label_id())
                } else {
                    format!("Turun ke {} dijeda 10 menit", mode.label_id())
                });
                false
            }
            UiAction::GuardCancelPending => {
                if self.guard.cancel_all_pending() {
                    self.status_toast = Some("Permintaan pelonggaran dibatalkan".to_string());
                }
                false
            }
            UiAction::GuardDismissAlert => {
                if self.guard_lock_remaining_secs == 0 {
                    self.guard_alert = None;
                }
                false
            }
            UiAction::WaterAdd250 => {
                self.wellness.add_water_ml(250);
                false
            }
            UiAction::Eye20Toggle => {
                self.wellness.toggle_eye20();
                false
            }
            UiAction::CycleTonePreset => {
                self.settings.tone_preset = self.settings.tone_preset.next();
                self.status_toast = Some(format!("Nada: {}", self.settings.tone_preset.label_id()));
                true
            }
            UiAction::ShelfRemove(idx) => {
                if let Some(removed) = self.shelf.remove(idx) {
                    let max_page = self.shelf.items.len().saturating_sub(1) / 3;
                    self.shelf_page = self.shelf_page.min(max_page);
                    self.status_toast = Some(format!("Dihapus dari Rak: {}", removed.name));
                }
                false
            }
            UiAction::ShelfPageDelta(delta) => {
                let max_page = self.shelf.items.len().saturating_sub(1) / 3;
                if delta < 0 {
                    self.shelf_page = self.shelf_page.saturating_sub(1);
                } else if delta > 0 {
                    self.shelf_page = (self.shelf_page + 1).min(max_page);
                }
                false
            }
            UiAction::ShelfClear => {
                self.shelf.clear();
                self.shelf_page = 0;
                self.status_toast = Some("Rak File dikosongkan".to_string());
                false
            }
            UiAction::ToggleFilesRightTab => {
                self.files_right_tab = if self.files_right_tab == 0 { 1 } else { 0 };
                false
            }
            UiAction::ClipboardRemove(idx) => {
                if self.clipboard.remove(idx) {
                    let max_page = self.clipboard.entries.len().saturating_sub(1) / 3;
                    self.clipboard_page = self.clipboard_page.min(max_page);
                }
                false
            }
            UiAction::ClipboardSendToShelf(idx) => {
                let paths_opt = self
                    .clipboard
                    .entries
                    .get(idx)
                    .and_then(|e| e.as_files())
                    .map(|v| v.to_vec());
                if let Some(paths) = paths_opt {
                    let added = self.shelf.push_paths(&paths);
                    self.shelf_page = 0;
                    if added > 0 {
                        self.status_toast =
                            Some(format!("{added} berkas dititipkan ke Rak File"));
                    }
                }
                false
            }
            UiAction::ClipboardPageDelta(delta) => {
                let max_page = self.clipboard.entries.len().saturating_sub(1) / 3;
                if delta < 0 {
                    self.clipboard_page = self.clipboard_page.saturating_sub(1);
                } else if delta > 0 {
                    self.clipboard_page = (self.clipboard_page + 1).min(max_page);
                }
                false
            }
            UiAction::ClipboardClear => {
                self.clipboard.clear();
                self.clipboard_page = 0;
                self.status_toast = Some("Riwayat clipboard dibersihkan".to_string());
                false
            }
            UiAction::NoteToggleTask(idx) => {
                self.notes.toggle_task(idx);
                false
            }
            UiAction::NoteCycleActive => {
                self.notes.cycle_active();
                false
            }
            UiAction::NoteToggleSticky => {
                self.notes.toggle_sticky_active();
                false
            }
            UiAction::ToolTogglePrompter => {
                self.prompter.open = !self.prompter.open;
                false
            }
            UiAction::PrompterTogglePlay => {
                self.prompter.playing = !self.prompter.playing;
                false
            }
            UiAction::PrompterSpeedDelta(d) => {
                self.prompter.adjust_speed(f32::from(d) * 8.0);
                false
            }
            UiAction::FinanceAddExpense50k => {
                let d = Local::now().format("%Y-%m-%d").to_string();
                self.finance.add_entry(TxKind::Expense, 50_000, "Pengeluaran cepat", &d);
                false
            }
            UiAction::FinanceAddIncome100k => {
                let d = Local::now().format("%Y-%m-%d").to_string();
                self.finance.add_entry(TxKind::Income, 100_000, "Pemasukan cepat", &d);
                false
            }
            UiAction::FinanceCycleCurrency => {
                self.finance.cycle_currency();
                false
            }
            UiAction::ToggleHideWindowsBanners => {
                self.settings.hide_windows_banners = !self.settings.hide_windows_banners;
                true
            }
            UiAction::ToggleDock => {
                self.settings.dock_enabled = !self.settings.dock_enabled;
                if !self.settings.dock_enabled {
                    self.settings.dock_hide_taskbar = false;
                }
                true
            }
            UiAction::ToggleDockMagnify => {
                self.settings.dock_magnify = !self.settings.dock_magnify;
                true
            }
            UiAction::ToggleDockHideTaskbar => {
                if self.settings.dock_enabled {
                    self.settings.dock_hide_taskbar = !self.settings.dock_hide_taskbar;
                }
                true
            }
            UiAction::ToggleStandby => {
                self.standby_open = !self.standby_open;
                false
            }
            UiAction::ToggleDesktopWidget => {
                self.settings.desktop_widget_enabled = !self.settings.desktop_widget_enabled;
                true
            }
            UiAction::CycleWallpaperKind => {
                self.settings.wallpaper_kind = self.settings.wallpaper_kind.next();
                true
            }
            UiAction::WhatsAppCallDismiss => {
                self.wa_incoming_caller = None;
                false
            }
            UiAction::OpenInlineInput(mode) => {
                self.inline_input = Some(InlineInputState::new(mode));
                self.set_expanded(true);
                false
            }
            UiAction::CancelInlineInput => {
                self.inline_input = None;
                false
            }
            UiAction::GuardRemoveCustomDomain(idx) => {
                if let Some(dom) = self.guard.blocker.domains.get(idx).cloned() {
                    self.guard
                        .request_remove_domain(&dom, now_ms(), blocker_delay_ms());
                    self.status_toast = Some(format!("Hapus {dom} masuk jeda 10 menit"));
                }
                false
            }
            UiAction::GuardRemoveCustomKeyword(idx) => {
                if let Some(kw) = self.guard.blocker.keywords.get(idx).cloned() {
                    self.guard
                        .request_remove_keyword(&kw, now_ms(), blocker_delay_ms());
                    self.status_toast = Some(format!("Hapus kata \"{kw}\" masuk jeda 10 menit"));
                }
                false
            }
            UiAction::AiCycleMode => {
                self.settings.ai_mode = self.settings.ai_mode.next();
                self.status_toast = Some(format!("Mode AI: {}", self.settings.ai_mode.label_id()));
                true
            }
            UiAction::AiToggleModel => {
                self.settings.ai_model_fast = !self.settings.ai_model_fast;
                self.status_toast = Some(if self.settings.ai_model_fast {
                    "Model AI: Gemini Flash Lite (Cepat)".to_string()
                } else {
                    "Model AI: Gemini Flash (Seimbang)".to_string()
                });
                true
            }
            UiAction::ToggleTopBar => {
                self.settings.topbar_enabled = !self.settings.topbar_enabled;
                true
            }
            UiAction::ToggleLaunchpad => {
                self.launchpad_open = !self.launchpad_open;
                if self.launchpad_open {
                    self.launchpad_query.clear();
                    self.launchpad_selected = 0;
                }
                false
            }
            UiAction::CycleDesktopWidgetMode => {
                self.settings.widget_mode = self.settings.widget_mode.next();
                true
            }
            UiAction::ToggleStartWithWindows => {
                self.settings.start_with_windows = !self.settings.start_with_windows;
                true
            }
            UiAction::GuardToggleAntiPorn => {
                let now = now_ms();
                let delay = blocker_delay_ms();
                let target = !self.guard.blocker.default_list;
                self.guard.set_default_list(target, now, delay);
                self.status_toast = Some(if target {
                    "Anti-Porn 18+ (Global & ID) diaktifkan".to_string()
                } else {
                    "Matikan Anti-Porn 18+ masuk jeda 10 menit".to_string()
                });
                false
            }
            UiAction::GuardListFilter(tab) => {
                self.guard_list_filter = tab.min(3);
                self.guard_list_page = 0;
                false
            }
            UiAction::GuardListPageDelta(delta) => {
                let total = self
                    .guard
                    .list_blocked_domains(self.guard_list_filter, &self.guard_search_query)
                    .len();
                let max_page = total.saturating_sub(1) / 6;
                if delta < 0 {
                    self.guard_list_page = self.guard_list_page.saturating_sub(1);
                } else if delta > 0 {
                    self.guard_list_page = (self.guard_list_page + 1).min(max_page);
                }
                false
            }
            UiAction::GuardRemoveVisibleRow(row_idx) => {
                let rows = self
                    .guard
                    .list_blocked_domains(self.guard_list_filter, &self.guard_search_query);
                let abs = self.guard_list_page * 6 + row_idx;
                if let Some(row) = rows.get(abs) {
                    if row.is_custom {
                        match row.kind {
                            GuardEntryKind::Domain => {
                                self.guard.request_remove_domain(
                                    &row.domain,
                                    now_ms(),
                                    blocker_delay_ms(),
                                );
                                self.status_toast =
                                    Some(format!("Hapus {} masuk jeda 10 menit", row.domain));
                            }
                            GuardEntryKind::Keyword => {
                                self.guard.request_remove_keyword(
                                    &row.domain,
                                    now_ms(),
                                    blocker_delay_ms(),
                                );
                                self.status_toast = Some(format!(
                                    "Hapus kata \"{}\" masuk jeda 10 menit",
                                    row.domain
                                ));
                            }
                        }
                    } else {
                        self.status_toast =
                            Some("Daftar Anti-Porn 18+ hanya dapat diatur lewat saklar Anti-Porn".into());
                    }
                }
                false
            }
            UiAction::SettingsFocusGuardAdd => {
                self.settings_input_focus = Some(SettingsInlineFocus::GuardAddDomain);
                false
            }
            UiAction::SettingsFocusGuardSearch => {
                self.settings_input_focus = Some(SettingsInlineFocus::GuardSearch);
                false
            }
            UiAction::SettingsSubmitGuardAdd => {
                let raw = self.settings_guard_input.trim().to_string();
                if !raw.is_empty() {
                    // Tab Kata Kunci (1) selalu menambah kata kunci; tab lain deteksi cerdas:
                    // format domain valid -> Domain, selain itu (kata/frasa) -> Kata Kunci!
                    let force_keyword = self.guard_list_filter == 1;
                    if !force_keyword && validate_domain(&raw).is_ok() {
                        match self.guard.add_domain(&raw) {
                            Ok(clean) => {
                                self.settings_guard_input.clear();
                                self.guard_list_filter = 0;
                                self.guard_list_page = 0;
                                self.status_toast = Some(format!("Domain diblokir: {clean}"));
                            }
                            Err(e) => {
                                self.status_toast = Some(e);
                            }
                        }
                    } else {
                        match self.guard.add_keyword(&raw) {
                            Ok(clean) => {
                                self.settings_guard_input.clear();
                                self.guard_list_filter = 1;
                                self.guard_list_page = 0;
                                self.status_toast =
                                    Some(format!("Kata kunci diblokir: \"{clean}\""));
                            }
                            Err(e) => {
                                self.status_toast = Some(e);
                            }
                        }
                    }
                }
                false
            }
            UiAction::OpenGuardSettings => {
                self.settings_open = true;
                self.settings_tab = 3;
                self.guard_list_filter = 3;
                self.guard_list_page = 0;
                false
            }
            UiAction::LauncherPageDelta(delta) => {
                let total = self.visible_launcher_indices().len();
                let max_page = total.saturating_sub(1) / 6;
                if delta < 0 {
                    self.launcher_page = self.launcher_page.saturating_sub(1);
                } else if delta > 0 {
                    self.launcher_page = (self.launcher_page + 1).min(max_page);
                }
                false
            }
            UiAction::LauncherTogglePin(app_idx) => {
                if let Some(app) = self.launcher_apps.get(app_idx) {
                    let key = app.name.clone();
                    if let Some(pos) = self
                        .settings
                        .launcher_pinned
                        .iter()
                        .position(|p| p.eq_ignore_ascii_case(&key))
                    {
                        self.settings.launcher_pinned.remove(pos);
                        self.status_toast = Some(format!("Lepas dari Launcher: {key}"));
                    } else {
                        self.settings.launcher_pinned.push(key.clone());
                        self.status_toast = Some(format!("Disematkan ke Launcher: {key}"));
                    }
                    self.launcher_page = 0;
                    true
                } else {
                    false
                }
            }
            UiAction::SettingsUtilitiesSubTab(sub) => {
                self.settings_utilities_subtab = sub.min(1);
                false
            }
            UiAction::SettingsLauncherPageDelta(delta) => {
                let max_page = self.launcher_apps.len().saturating_sub(1) / 7;
                if delta < 0 {
                    self.settings_launcher_page = self.settings_launcher_page.saturating_sub(1);
                } else if delta > 0 {
                    self.settings_launcher_page = (self.settings_launcher_page + 1).min(max_page);
                }
                false
            }
            UiAction::OpenLauncherSettings => {
                self.settings_open = true;
                self.settings_tab = 4;
                self.settings_utilities_subtab = 1;
                self.settings_launcher_page = 0;
                false
            }
            UiAction::CycleDockMaterial => {
                self.settings.dock_material = self.settings.dock_material.next();
                self.status_toast = Some(format!(
                    "Gaya Dock: {}",
                    self.settings.dock_material.label_id()
                ));
                true
            }
            UiAction::DockTogglePinItem(idx) => {
                if let Some(item) = self.dock_items.get(idx) {
                    let target = if item.target.is_empty() {
                        item.name.clone()
                    } else {
                        item.target.clone()
                    };
                    if let Some(pos) = self
                        .settings
                        .dock_pinned
                        .iter()
                        .position(|p| p.eq_ignore_ascii_case(&target))
                    {
                        self.settings.dock_pinned.remove(pos);
                        self.status_toast = Some(format!("Lepas dari Dock: {}", item.name));
                    } else {
                        self.settings.dock_pinned.push(target);
                        self.status_toast = Some(format!("Disematkan ke Dock: {}", item.name));
                    }
                    true
                } else {
                    false
                }
            }
            UiAction::DockToggleStack(kind) => {
                self.dock_stack_open = if self.dock_stack_open == Some(kind) {
                    None
                } else {
                    Some(kind)
                };
                false
            }
            UiAction::DockCloseStack => {
                self.dock_stack_open = None;
                false
            }
            UiAction::ToggleControlCenterFlyout => {
                self.cc_flyout_open = !self.cc_flyout_open;
                false
            }
            UiAction::ControlCenterSetVolumePct(pct) => {
                self.master_volume_pct = pct.min(100);
                false
            }
            UiAction::ControlCenterSetBrightnessPct(pct) => {
                self.brightness_pct = pct.clamp(10, 100);
                false
            }
            UiAction::ControlCenterSetProjection(mode) => {
                self.settings.display_projection = mode;
                self.status_toast = Some(format!("Proyeksi Layar: {}", mode.label_id()));
                true
            }
            UiAction::SettingsProSubTab(sub) => {
                self.settings_pro_subtab = sub.min(2);
                false
            }
            UiAction::WidgetToggleKind(kind) => {
                let added = self.settings.toggle_desktop_widget_kind(kind);
                self.status_toast = Some(if added {
                    format!("Widget {} ditampilkan di desktop", kind.label_id())
                } else {
                    format!("Widget {} ditutup", kind.label_id())
                });
                true
            }
            UiAction::WidgetRemoveId(id) => {
                self.settings.remove_desktop_widget(id);
                true
            }
            UiAction::WidgetCycleSizeId(id) => {
                self.settings.cycle_desktop_widget_size(id);
                true
            }
            UiAction::WidgetClearAll => {
                self.settings.desktop_widgets.clear();
                self.settings.desktop_widget_enabled = false;
                self.status_toast = Some("Semua Desktop Widget ditutup".into());
                true
            }
            UiAction::ToggleWallpaperGrain => {
                self.settings.wallpaper_grain = !self.settings.wallpaper_grain;
                true
            }
            UiAction::CycleWallpaperRotate => {
                self.settings.wallpaper_auto_rotate_mins =
                    match self.settings.wallpaper_auto_rotate_mins {
                        0 => 15,
                        15 => 30,
                        30 => 60,
                        _ => 0,
                    };
                true
            }
            UiAction::ToggleCapsLockHud => {
                self.settings.caps_lock_hud_enabled = !self.settings.caps_lock_hud_enabled;
                true
            }
            UiAction::SettingsGeneralSubTab(sub) => {
                self.settings_general_subtab = sub.min(1);
                false
            }
            UiAction::SetNotifUiStyle(style) => {
                self.settings.notif_ui_style = style;
                self.status_toast = Some(format!(
                    "Gaya notif: {} — {}",
                    style.label_id(),
                    style.desc_id()
                ));
                true
            }
            UiAction::ToggleIdleCompanion => {
                self.settings.show_idle_blink = !self.settings.show_idle_blink;
                if !self.settings.show_idle_blink {
                    self.companion.dismiss_speech();
                } else if self.settings.notif_greeting_enabled {
                    self.companion
                        .trigger_greeting(Local::now().time(), self.settings.language);
                }
                true
            }
            UiAction::TogglePrayerReminder => {
                self.settings.prayer_reminder_enabled = !self.settings.prayer_reminder_enabled;
                self.status_toast = Some(if self.settings.prayer_reminder_enabled {
                    "Notif waktu salat diaktifkan".to_string()
                } else {
                    "Notif waktu salat dimatikan".to_string()
                });
                true
            }
            UiAction::ToggleNotifGreeting => {
                self.settings.notif_greeting_enabled = !self.settings.notif_greeting_enabled;
                self.status_toast = Some(if self.settings.notif_greeting_enabled {
                    "Sapaan idle 'Hi!' diaktifkan".to_string()
                } else {
                    "Sapaan idle 'Hi!' dimatikan".to_string()
                });
                true
            }
            UiAction::ToggleNotifTypingCare => {
                self.settings.notif_typing_care_enabled = !self.settings.notif_typing_care_enabled;
                self.status_toast = Some(if self.settings.notif_typing_care_enabled {
                    "Pengingat fokus ketik & mata 20-20-20 aktif".to_string()
                } else {
                    "Pengingat fokus ketik & mata dimatikan".to_string()
                });
                true
            }
            UiAction::ToggleNotifMusic => {
                self.settings.notif_music_enabled = !self.settings.notif_music_enabled;
                self.status_toast = Some(if self.settings.notif_music_enabled {
                    "Notif bisikan ganti lagu aktif".to_string()
                } else {
                    "Notif ganti lagu dimatikan".to_string()
                });
                true
            }
            UiAction::ToggleNotifWellnessBattery => {
                self.settings.notif_wellness_battery_enabled =
                    !self.settings.notif_wellness_battery_enabled;
                self.status_toast = Some(if self.settings.notif_wellness_battery_enabled {
                    "Pengingat minum air & baterai lemah aktif".to_string()
                } else {
                    "Pengingat minum air & baterai dimatikan".to_string()
                });
                true
            }
            UiAction::CompanionTestGreeting => {
                self.settings.pinned = false;
                self.set_expanded(false);
                self.drag.reset_home();
                self.companion
                    .trigger_greeting(Local::now().time(), self.settings.language);
                self.status_toast = Some("Pratinjau sapaan 'Hi!' aktif di notch".to_string());
                false
            }
            UiAction::CompanionTestPrayerReminder => {
                self.settings.pinned = false;
                self.set_expanded(false);
                self.drag.reset_home();
                let (name, target_min, _) = self.prayer_schedule.next_after(Local::now().time());
                self.companion.trigger_prayer_reminder(
                    name,
                    target_min,
                    None,
                    self.settings.language,
                    self.quiet_mode,
                );
                self.status_toast = Some(format!(
                    "Pratinjau notif salat {} tampil di notch",
                    name.label()
                ));
                false
            }
            UiAction::CompanionTestTypingCare => {
                self.settings.pinned = false;
                self.set_expanded(false);
                self.drag.reset_home();
                self.companion.trigger_typing_care(self.settings.language);
                self.status_toast = Some("Pratinjau notif kondisi mengetik aktif".to_string());
                false
            }
            UiAction::CompanionTestMusic => {
                self.settings.pinned = false;
                self.set_expanded(false);
                self.drag.reset_home();
                let title = if self.music_playing && !self.music_title.is_empty() {
                    self.music_title.clone()
                } else {
                    "Langit di Balik Jendela".to_string()
                };
                self.companion.trigger_music_whisper(&title);
                self.status_toast = Some("Pratinjau notif musik aktif di notch".to_string());
                false
            }
            UiAction::CompanionTestWater => {
                self.settings.pinned = false;
                self.set_expanded(false);
                self.drag.reset_home();
                self.companion.trigger_water_reminder(self.settings.language);
                self.status_toast = Some("Pratinjau pengingat minum air aktif".to_string());
                false
            }
            UiAction::CycleIdleBloomDelay => {
                self.settings.idle_bloom_delay_secs = match self.settings.idle_bloom_delay_secs {
                    0 => 60,
                    1..=90 => 120,
                    91..=150 => 180,
                    151..=240 => 300,
                    _ => 0,
                };
                self.status_toast = Some(if self.settings.idle_bloom_delay_secs == 0 {
                    "Auto-Bloom saat idle dimatikan".to_string()
                } else {
                    format!(
                        "Auto-Bloom aktif setelah {} menit diam",
                        self.settings.idle_bloom_delay_secs / 60
                    )
                });
                true
            }
            UiAction::PreviewIdleBloom => {
                self.settings.pinned = false;
                self.expanded = false;
                self.expand_spring.set_target(0.0);
                self.companion.dismiss_speech();
                self.drag.reset_home();
                self.idle_bloom_active = true;
                self.idle_bloom_spring.set_target(1.0);
                self.last_bloom_media_key = self.current_bloom_media_key();
                self.last_bloom_notes_sig = self.current_notes_sig();
                self.last_bloom_unread = self.unread_notifications;
                self.status_toast =
                    Some("Mode Auto-Bloom aktif — gerakkan mouse/ketik untuk kembali jadi Notch".into());
                false
            }
            UiAction::ToggleNotifWindows => {
                self.settings.notif_windows_enabled = !self.settings.notif_windows_enabled;
                true
            }
            UiAction::ToggleNotifEdgeBloom => {
                self.settings.notif_edge_bloom_enabled = !self.settings.notif_edge_bloom_enabled;
                true
            }
            UiAction::CycleNotifEdgeBloomMode => {
                self.settings.notif_edge_bloom_mode = self.settings.notif_edge_bloom_mode.next();
                true
            }
            UiAction::CycleNotifEdgeBloomIntensity => {
                self.settings.notif_edge_bloom_intensity = match self.settings.notif_edge_bloom_intensity {
                    0..=55 => 75,
                    56..=89 => 100,
                    _ => 45,
                };
                true
            }
            UiAction::CompanionTestWindowsNotif => {
                self.settings.pinned = false;
                self.expanded = false;
                self.expand_spring.set_target(0.0);
                let sample = WindowsNotificationItem {
                    id: now_ms(),
                    app_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                    app_name: "WhatsApp".into(),
                    title: "Rina".into(),
                    body: "File desain revisi final sudah beres, yuk dicek dulu sebelum dikirim!".into(),
                    arrival_unix_ms: now_ms(),
                    category: crate::notifications::WindowsNotifCategory::Message,
                    unread: true,
                };
                self.on_windows_notifications(vec![sample], false);
                false
            }
            UiAction::NotifSetFilter(tab) => {
                self.notif_center.filter = tab;
                false
            }
            UiAction::NotifMarkAllRead => {
                self.notif_center.mark_all_read();
                self.unread_notifications = 0;
                false
            }
            UiAction::NotifMarkRead(id) => {
                self.notif_center.mark_read(id);
                self.unread_notifications = self.notif_center.unread_count();
                false
            }
            UiAction::NotifDismiss(id) => {
                self.notif_center.dismiss(id);
                self.unread_notifications = self.notif_center.unread_count();
                false
            }
            UiAction::NotifClearAll => {
                self.notif_center.clear_all();
                self.unread_notifications = 0;
                false
            }
            UiAction::PreviewIntroHello => {
                self.settings.pinned = false;
                self.expanded = false;
                self.expand_spring.set_target(0.0);
                self.companion.dismiss_speech();
                self.drag.reset_home();
                self.intro_hello.start();
                false
            }
            UiAction::PreviewCenterEyesHai => {
                self.settings.pinned = false;
                self.expanded = false;
                self.expand_spring.set_target(0.0);
                self.companion.dismiss_speech();
                self.drag.reset_home();
                self.intro_hello.cancel();
                self.center_eyes.trigger_now(true);
                false
            }
            UiAction::ToggleIdleLyrics => {
                self.settings.idle_lyrics_enabled = !self.settings.idle_lyrics_enabled;
                if self.settings.idle_lyrics_enabled {
                    self.settings.lyrics_enabled = true;
                }
                true
            }
            UiAction::LyricsOffsetDelta(delta) => {
                self.lyrics_offset_ms = (self.lyrics_offset_ms + delta).clamp(-10_000, 10_000);
                let sec = self.lyrics_offset_ms as f32 / 1000.0;
                self.status_toast = Some(if self.lyrics_offset_ms == 0 {
                    "Sinkron lirik: 0.0s (default)".to_string()
                } else {
                    format!("Sinkron lirik: {sec:+.1}s")
                });
                if let Some(line) = self.current_lyric_line().map(str::to_string) {
                    self.lyric_slide.sync_line(&line);
                }
                false
            }
            UiAction::LyricsReload => {
                self.lyrics_lines.clear();
                self.lyric_slide.last_line.clear();
                self.lyric_slide.slide_t = 1.0;
                self.lyrics_status = if self.has_active_media() {
                    LyricsLoadStatus::Loading
                } else {
                    LyricsLoadStatus::Idle
                };
                self.status_toast = Some("Memuat ulang lirik...".to_string());
                false
            }
            UiAction::StartTaskFocus(idx) => {
                let task_title = self
                    .notes
                    .active_note()
                    .and_then(|note| note.tasks.get(idx))
                    .map(|task| task.text.clone());
                if let Some(title) = task_title {
                    self.active_focus_task = Some(title.clone());
                    if !self.wellness.pomodoro_running {
                        self.wellness.toggle_pomodoro();
                    }
                    self.active_page = NotchPage::Focus;
                    self.focus_sub_tab = 0;
                    self.set_expanded(true);
                    self.status_toast = Some(format!("Fokus dimulai: {title}"));
                }
                false
            }
            UiAction::SelectRecentColor(idx) => {
                if let Some(hex) = self.recent_picked_colors.get(idx).cloned() {
                    self.last_picked_color_hex = hex.clone();
                    self.status_toast = Some(format!("Warna {hex} dipilih"));
                }
                false
            }
            UiAction::ToggleInlinePrompter => {
                self.inline_prompter_view = !self.inline_prompter_view;
                self.active_page = NotchPage::Tools;
                self.tools_filter = 1;
                self.set_expanded(true);
                false
            }
            UiAction::PrompterReset => {
                self.prompter.scroll_px = 0.0;
                false
            }
            UiAction::SubmitInlineInput
            | UiAction::DockCloseItem(_)
            | UiAction::DockMinimizeItem(_)
            | UiAction::DockOpenDownloadEntry(_)
            | UiAction::DockEmptyRecycleBin
            | UiAction::ControlCenterOpenBluetooth
            | UiAction::ControlCenterRestartPc
            | UiAction::ExportLayoutJson
            | UiAction::ImportLayoutJson
            | UiAction::LaunchpadActivate(_)
            | UiAction::ToggleVoiceMemo
            | UiAction::OpenDownloadsFolder
            | UiAction::OpenRecycleBin
            | UiAction::ImportIcsFromClipboard
            | UiAction::MediaPrev
            | UiAction::MediaTogglePlay
            | UiAction::MediaNext
            | UiAction::AudioToggleMute(_)
            | UiAction::MasterVolumeStep(_)
            | UiAction::BrightnessStep(_)
            | UiAction::GuardAddDomainFromClipboard
            | UiAction::GuardInstallHostsHelper
            | UiAction::PlayTestTone
            | UiAction::ShelfOpen(_)
            | UiAction::ShelfCopyFile(_)
            | UiAction::ShelfCopyAll
            | UiAction::ShelfAddFromClipboard
            | UiAction::ShelfCompressZip
            | UiAction::ShelfConvertFirst
            | UiAction::ClipboardCopy(_)
            | UiAction::ClipboardRefreshNow
            | UiAction::NoteAddFromClipboard
            | UiAction::ToolScreenSnipOcr
            | UiAction::ToolColorPicker
            | UiAction::PrompterLoadClipboard
            | UiAction::ToolCameraMirror
            | UiAction::ToolDictationTrigger
            | UiAction::ToolToggleLanTransfer
            | UiAction::ToolAiAskClipboard
            | UiAction::ToolAiSaveKeyFromClipboard
            | UiAction::FinanceRefreshRates
            | UiAction::LaunchApp(_)
            | UiAction::DockActivateItem(_)
            | UiAction::ApplyProceduralWallpaper
            | UiAction::ControlCenterLockPc
            | UiAction::ControlCenterSleepPc
            | UiAction::ControlCenterNightLight
            | UiAction::ControlCenterOpenWifi
            | UiAction::QuitApp => false,
        }
    }

    /// Apakah ada sesi media nyata yang sedang aktif (sedang diputar maupun di-pause).
    pub fn has_active_media(&self) -> bool {
        self.music_playing
            || (!self.music_title.trim().is_empty() && self.music_title != "Tidak ada media aktif")
    }

    /// Kunci unik lagu aktif (`judul|artis`) untuk memvalidasi hasil lirik asinkron.
    pub fn current_song_key(&self) -> String {
        format!("{}|{}", self.music_title.trim(), self.music_artist.trim())
    }

    /// Membersihkan lirik lama saat judul/artis lagu berganti agar tidak menempel ke lagu baru.
    pub fn clear_lyrics_for_new_song(&mut self) {
        self.lyrics_lines.clear();
        self.lyrics_offset_ms = 0;
        self.lyric_slide.last_line.clear();
        self.lyric_slide.slide_t = 1.0;
        self.lyrics_song_key = self.current_song_key();
        self.lyrics_status = if self.has_active_media() {
            LyricsLoadStatus::Loading
        } else {
            LyricsLoadStatus::Idle
        };
    }

    /// Posisi efektif pemutaran lirik (ms): posisi lagu + offset sinkron manual + 220 ms lead animasi slide.
    pub fn effective_lyric_pos_ms(&self) -> u64 {
        ((self.music_position_ms as i64) + i64::from(self.lyrics_offset_ms) + 220).max(0) as u64
    }

    /// Mengembalikan baris lirik yang cocok dengan posisi lagu saat ini (tanpa bocor saat masa intro panjang).
    pub fn current_lyric_line(&self) -> Option<&str> {
        let first = self.lyrics_lines.first()?;
        let pos = self.effective_lyric_pos_ms();
        if pos.saturating_add(450) < first.at_ms {
            return None;
        }
        self.lyrics_lines
            .iter()
            .rev()
            .find(|l| l.at_ms <= pos)
            .or(Some(first))
            .map(|l| l.text.as_str())
    }

    /// Mengembalikan jendela 3 baris lirik `(sebelumnya, aktif, berikutnya)` untuk tampilan Inline Synchronized Lyrics ala Aya Notch Pro.
    pub fn current_lyric_window(&self) -> (Option<&str>, Option<&str>, Option<&str>) {
        let Some(first) = self.lyrics_lines.first() else {
            return (None, None, None);
        };
        let pos = self.effective_lyric_pos_ms();
        if pos.saturating_add(450) < first.at_ms {
            return (None, None, Some(first.text.as_str()));
        }
        let idx = self
            .lyrics_lines
            .iter()
            .rposition(|l| l.at_ms <= pos)
            .unwrap_or(0);
        let prev = idx
            .checked_sub(1)
            .and_then(|i| self.lyrics_lines.get(i))
            .map(|l| l.text.as_str());
        let cur = self.lyrics_lines.get(idx).map(|l| l.text.as_str());
        let next = self.lyrics_lines.get(idx + 1).map(|l| l.text.as_str());
        (prev, cur, next)
    }

    /// Memajukan jam lagu lokal di antara poll GSMTC (hemat daya: mengembalikan `true` hanya saat baris lirik atau detik tampilan berubah).
    pub fn advance_music_clock(&mut self, dt_ms: u32) -> bool {
        if !self.music_playing || dt_ms == 0 {
            return false;
        }
        let prev_sec = self.music_position_ms / 1000;
        let next_pos = self.music_position_ms.saturating_add(u64::from(dt_ms));
        self.music_position_ms = if self.music_duration_ms > 0 {
            next_pos.min(self.music_duration_ms)
        } else {
            next_pos
        };
        if self.music_duration_ms > 0 {
            self.music_progress =
                (self.music_position_ms as f32 / self.music_duration_ms as f32).clamp(0.0, 1.0);
        }
        let line_changed = match self.current_lyric_line().map(str::to_string) {
            Some(line) => self.lyric_slide.sync_line(&line),
            None => {
                if !self.lyric_slide.last_line.is_empty() {
                    self.lyric_slide.last_line.clear();
                    self.lyric_slide.slide_t = 1.0;
                    true
                } else {
                    false
                }
            }
        };
        let music_page_sec_changed = self.expanded
            && self.active_page == NotchPage::Music
            && (self.music_position_ms / 1000 != prev_sec);
        line_changed || music_page_sec_changed
    }

    /// Maju satu frame animasi; mengembalikan `true` jika perlu frame berikutnya (0% CPU saat `false`).
    pub fn tick(&mut self, dt_ms: u32) -> bool {
        // Spring buka/tutup asimetris halus ala Dynamic Island / Aya Notch:
        // Buka: underdamped lembut sehingga morph Dynamic Island melebar terlihat jelas & elegan;
        // Tutup: critically damped halus (0 pantulan) kembali rapi ke kapsul idle.
        let opening = self.expand_spring.target > self.expand_spring.value;
        let cfg = match (self.settings.fast_motion, opening) {
            (true, true) => SpringConfig {
                stiffness: 295.0,
                damping: 25.5,
                epsilon: 0.002,
            },
            (true, false) => SpringConfig {
                stiffness: 380.0,
                damping: 38.5,
                epsilon: 0.002,
            },
            (false, true) => SpringConfig {
                stiffness: 205.0,
                damping: 21.0,
                epsilon: 0.002,
            },
            (false, false) => SpringConfig {
                stiffness: 315.0,
                damping: 35.0,
                epsilon: 0.002,
            },
        };
        let exp_moving = self.expand_spring.step(
            (dt_ms as f32) / 1000.0,
            cfg,
            self.settings.reduced_motion,
        );
        // Transisi halus efek hover tombol/menu (`0.0 -> 1.0` dalam 110 ms)
        if self.hovered_action != self.last_hovered_action {
            self.last_hovered_action = self.hovered_action;
            self.hover_anim_t = if self.hovered_action.is_some() { 0.15 } else { 0.0 };
        }
        let hover_moving = if self.hovered_action.is_some() && self.hover_anim_t < 1.0 {
            if self.settings.reduced_motion {
                self.hover_anim_t = 1.0;
                false
            } else {
                self.hover_anim_t = (self.hover_anim_t + (dt_ms as f32) / 110.0).min(1.0);
                self.hover_anim_t < 1.0
            }
        } else {
            false
        };
        let drag_moving = self.drag.tick(dt_ms, self.settings.reduced_motion);
        let prompter_moving = self.prompter.tick(dt_ms);
        let comp_moving = self.companion.tick_frame(dt_ms, self.settings.reduced_motion);
        let bloom_moving = self.idle_bloom_spring.step(
            (dt_ms as f32) / 1000.0,
            SpringConfig::NORMAL,
            self.settings.reduced_motion,
        );
        let intro_moving = self.intro_hello.tick(dt_ms, self.settings.reduced_motion);
        let tactile_moving = self.tactile.tick(dt_ms, self.settings.reduced_motion);
        let peek_moving = self.periodic_peek.tick_frame(dt_ms);
        let can_center_eyes = !self.expanded
            && self.drag.can_expand_menu()
            && !self.companion.is_speaking()
            && !self.intro_hello.active
            && !self.idle_bloom_active
            && !self.music_playing
            && !self.cam_active
            && !self.mic_active
            && self.settings.show_idle_blink
            && self.settings.effective_shape() != NotchShape::Minimal
            && self.settings.effective_shape() != NotchShape::DualNotch;
        let eyes_moving = self.center_eyes.tick(
            dt_ms,
            can_center_eyes,
            None,
            self.settings.reduced_motion,
        );
        if self.music_playing && self.settings.idle_lyrics_enabled {
            if let Some(line) = self.current_lyric_line().map(str::to_string) {
                self.lyric_slide.sync_line(&line);
            }
        }
        let lyric_moving = self.lyric_slide.tick(dt_ms, self.settings.reduced_motion);
        self.blink_phase = 1.0 - self.companion.blink_openness;
        exp_moving
            || hover_moving
            || drag_moving
            || prompter_moving
            || comp_moving
            || bloom_moving
            || intro_moving
            || tactile_moving
            || peek_moving
            || eyes_moving
            || lyric_moving
    }

    /// Membangun daftar perintah Command Palette (`Ctrl+K`) tersaring dengan fuzzy match ringan.
    pub fn palette_commands(&self) -> Vec<PaletteCommand> {
        let lang = self.settings.language;
        let mut items = Vec::with_capacity(16);

        for &page in &NotchPage::ALL {
            let num = match page.index() {
                0 => "1",
                1 => "2",
                2 => "3",
                3 => "4",
                4 => "5",
                5 => "6",
                6 => "7",
                _ => "8",
            };
            items.push(PaletteCommand {
                title: page_label(lang, page).to_string(),
                subtitle: "Notch".to_string(),
                action: UiAction::SelectPage(page),
                shortcut: num,
            });
        }

        items.push(PaletteCommand {
            title: if self.settings.hidden_to_line {
                t(lang, TextKey::TrayShowOverlay).to_string()
            } else {
                t(lang, TextKey::TrayHideToLine).to_string()
            },
            subtitle: "Overlay / Glass Island".to_string(),
            action: UiAction::ToggleHideToLine,
            shortcut: "Ctrl+Shift+H",
        });
        items.push(PaletteCommand {
            title: t(lang, TextKey::ActionSettings).to_string(),
            subtitle: t(lang, TextKey::SettingsTitle).to_string(),
            action: UiAction::OpenSettings,
            shortcut: "Ctrl+,",
        });
        items.push(PaletteCommand {
            title: t(lang, TextKey::ShapeFloating).to_string(),
            subtitle: t(lang, TextKey::SettingsShapeLabel).to_string(),
            action: UiAction::SetShape(NotchShape::Floating),
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: t(lang, TextKey::ShapeAttached).to_string(),
            subtitle: t(lang, TextKey::SettingsShapeLabel).to_string(),
            action: UiAction::SetShape(NotchShape::Attached),
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Focus Guard · Pemblokir Situs".to_string(),
            subtitle: format!("Ketat: {}", self.guard.blocker.strict_mode.label_id()),
            action: UiAction::GuardCycleStrictMode,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Focus Guard · Blokir Kata Kunci Baru".to_string(),
            subtitle: "Blokir kata/frasa di judul tab & pencarian browser".to_string(),
            action: UiAction::OpenInlineInput(InlineInputMode::GuardAddKeyword),
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Screen Snip + OCR Lokal".to_string(),
            subtitle: "Tangkap layar & baca teks (WinRT OCR)".to_string(),
            action: UiAction::ToolScreenSnipOcr,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Color Picker Loupe".to_string(),
            subtitle: "Ambil warna HEX piksel layar".to_string(),
            action: UiAction::ToolColorPicker,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Teleprompter Kamera".to_string(),
            subtitle: "Buka/tutup teks gulir di bawah kamera".to_string(),
            action: UiAction::ToolTogglePrompter,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Rak File · Salin Semua Berkas".to_string(),
            subtitle: format!("Salin {} berkas di Rak siap Ctrl+V", self.shelf.items.len()),
            action: UiAction::ShelfCopyAll,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Rak File · Titip dari Clipboard".to_string(),
            subtitle: "Ambil file yang baru disalin di Explorer ke Rak".to_string(),
            action: UiAction::ShelfAddFromClipboard,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Transfer File HP (LAN + QR)".to_string(),
            subtitle: "Kirim file HP <-> PC lokal".to_string(),
            action: UiAction::ToolToggleLanTransfer,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Bottom Dock ala macOS".to_string(),
            subtitle: if self.settings.dock_enabled { "Aktif" } else { "Mati" }.to_string(),
            action: UiAction::ToggleDock,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Standby Mode (Jam Malam)".to_string(),
            subtitle: "Tampilan layar siaga OLED".to_string(),
            action: UiAction::ToggleStandby,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Desktop Widget Melayang".to_string(),
            subtitle: "Jam, Salat, Streak, Token AI".to_string(),
            action: UiAction::ToggleDesktopWidget,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Terapkan Wallpaper Prosedural".to_string(),
            subtitle: self.settings.wallpaper_kind.label_id().to_string(),
            action: UiAction::ApplyProceduralWallpaper,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Floating Lyrics Window".to_string(),
            subtitle: "Jendela lirik melayang LRCLIB".to_string(),
            action: UiAction::ToggleFloatingLyrics,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Uji Intro Cursive 'hello'".to_string(),
            subtitle: "Animasi startup khas Aya Notch (372 DIP)".to_string(),
            action: UiAction::PreviewIntroHello,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Uji Mata Idle 'Hai!'".to_string(),
            subtitle: "Center-Stage IdleEyes + senyum ^ ^ Hai!".to_string(),
            action: UiAction::PreviewCenterEyesHai,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Uji Notifikasi Windows di Notch".to_string(),
            subtitle: "Simulasi toast masuk meski Banner Windows mati".to_string(),
            action: UiAction::CompanionTestWindowsNotif,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Buka Launchpad Aplikasi".to_string(),
            subtitle: "Grid aplikasi penuh + pencarian cepat".to_string(),
            action: UiAction::ToggleLaunchpad,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Desktop Top Bar ala macOS".to_string(),
            subtitle: "Bilah menu atas aplikasi aktif".to_string(),
            action: UiAction::ToggleTopBar,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Screen Snip + OCR Wilayah".to_string(),
            subtitle: "Tarik area layar & ekstrak teks WinRT".to_string(),
            action: UiAction::ToolScreenSnipOcr,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Color Picker Loupe (HEX/RGB/HSL)".to_string(),
            subtitle: "Ambil warna piksel mana pun di layar".to_string(),
            action: UiAction::ToolColorPicker,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Rekam Memo Suara Offline (.WAV)".to_string(),
            subtitle: "Perekam mikrofon lokal tanpa cloud".to_string(),
            action: UiAction::ToggleVoiceMemo,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Sapa Notch (Uji 'Hi!' & Mata Senyum)".to_string(),
            subtitle: "Tampilkan obrolan sapaan interaktif di kapsul idle".to_string(),
            action: UiAction::CompanionTestGreeting,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Uji Pengingat Waktu Salat (Obrolan & Masjid)".to_string(),
            subtitle: "Pratinjau balon obrolan waktu salat & nada adzan".to_string(),
            action: UiAction::CompanionTestPrayerReminder,
            shortcut: "",
        });
        items.push(PaletteCommand {
            title: "Uji Transisi Auto-Bloom Idle (Cahaya Hijau)".to_string(),
            subtitle: "Ubah notch idle jadi cahaya bloom; interaksi apa pun mengembalikannya".to_string(),
            action: UiAction::PreviewIdleBloom,
            shortcut: "",
        });

        let q = self.palette_query.trim().to_lowercase();
        if q.is_empty() {
            return items;
        }
        items
            .into_iter()
            .filter(|cmd| {
                fuzzy_contains(&cmd.title.to_lowercase(), &q)
                    || fuzzy_contains(&cmd.subtitle.to_lowercase(), &q)
            })
            .collect()
    }

    /// Mengembalikan indeks `launcher_apps` untuk tampilan Notch Launcher.
    /// Jika pengguna menyematkan aplikasi pilihan di `settings.launcher_pinned`, urutan tersebut dipakai!
    /// Jika belum ada yang disematkan, menampilkan seluruh aplikasi bersih hasil pindai.
    pub fn visible_launcher_indices(&self) -> Vec<usize> {
        if !self.settings.launcher_pinned.is_empty() {
            let mut pinned = Vec::new();
            for pin in &self.settings.launcher_pinned {
                if let Some(idx) = self
                    .launcher_apps
                    .iter()
                    .position(|a| a.name.eq_ignore_ascii_case(pin) || a.path.eq_ignore_ascii_case(pin))
                {
                    if !pinned.contains(&idx) {
                        pinned.push(idx);
                    }
                }
            }
            if !pinned.is_empty() {
                return pinned;
            }
        }
        (0..self.launcher_apps.len()).collect()
    }

    pub fn is_launcher_app_pinned(&self, app_idx: usize) -> bool {
        let Some(app) = self.launcher_apps.get(app_idx) else {
            return false;
        };
        self.settings
            .launcher_pinned
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&app.name) || p.eq_ignore_ascii_case(&app.path))
    }

    /// Mengembalikan indeks `launcher_apps` yang cocok dengan kueri Launchpad saat ini.
    pub fn filtered_launchpad_indices(&self) -> Vec<usize> {
        let q = self.launchpad_query.trim().to_lowercase();
        self.launcher_apps
            .iter()
            .enumerate()
            .filter(|(_, app)| q.is_empty() || fuzzy_contains(&app.name.to_lowercase(), &q))
            .map(|(i, _)| i)
            .collect()
    }
}

fn format_indonesian_short_date(date: NaiveDate) -> String {
    use chrono::{Datelike, Weekday};
    let day_name = match date.weekday() {
        Weekday::Mon => "Senin",
        Weekday::Tue => "Selasa",
        Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis",
        Weekday::Fri => "Jumat",
        Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    };
    let month_name = match date.month() {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "Mei",
        6 => "Jun",
        7 => "Jul",
        8 => "Agu",
        9 => "Sep",
        10 => "Okt",
        11 => "Nov",
        _ => "Des",
    };
    format!("{day_name}, {} {month_name}", date.day())
}

fn fuzzy_contains(haystack: &str, needle: &str) -> bool {
    if haystack.contains(needle) {
        return true;
    }
    let mut chars = needle.chars();
    let mut current = match chars.next() {
        Some(c) => c,
        None => return true,
    };
    for h in haystack.chars() {
        if h == current {
            match chars.next() {
                Some(next) => current = next,
                None => return true,
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_to_line_action_collapses_expanded_menu_to_bloom_line() {
        let mut st = ShellState::new(Settings::default());
        st.set_expanded(true);
        assert!(st.expanded);

        assert!(st.dispatch(UiAction::ToggleHideToLine));
        assert!(st.settings.hidden_to_line);
        assert_eq!(st.settings.effective_shape(), NotchShape::Minimal);
        assert!(!st.expanded);

        // Toggle lagi mengembalikan bentuk Floating
        assert!(st.dispatch(UiAction::ToggleHideToLine));
        assert!(!st.settings.hidden_to_line);
        assert_eq!(st.settings.effective_shape(), NotchShape::Floating);
    }

    #[test]
    fn hover_cannot_open_menu_while_drag_aside_is_holding() {
        let mut st = ShellState::new(Settings::default());
        let home = RectF::new(857.0, 8.0, 206.0, 36.0);
        let work = RectF::new(0.0, 0.0, 1920.0, 1040.0);

        st.on_idle_pointer_down(960.0, 26.0);
        assert!(st.on_idle_pointer_move(1150.0, 90.0, home, work));
        assert_eq!(st.on_idle_pointer_up(), ReleaseOutcome::DragReleased);

        st.on_hover_enter();
        assert!(!st.expanded, "Hover must NOT expand overlay while Holding off-anchor");
    }

    #[test]
    fn command_palette_filters_pages_and_hide_line_shortcut() {
        let mut st = ShellState::new(Settings::default());
        st.palette_query = "garis".to_string();
        let hits = st.palette_commands();
        assert!(
            hits.iter().any(|c| c.action == UiAction::ToggleHideToLine),
            "Expected Hide-to-Line command in filtered palette: {hits:?}"
        );

        st.palette_query = "msk".to_string();
        let fuzzy = st.palette_commands();
        assert!(fuzzy.iter().any(|c| c.action == UiAction::SelectPage(NotchPage::Music)));
    }

    #[test]
    fn tap_with_touch_jitter_opens_notch_when_drag_mode_is_on() {
        let mut st = ShellState::new(Settings {
            click_to_open: false,
            drag_aside_enabled: true,
            ..Settings::default()
        });
        let home = RectF::new(864.0, 6.0, 192.0, 34.0);
        let work = RectF::new(0.0, 0.0, 1920.0, 1040.0);

        st.on_idle_pointer_down(960.0, 22.0);
        // Sentuhan jari bergeser ~6.4 dip sebelum lepas
        let dragging = st.on_idle_pointer_move(965.0, 26.0, home, work);
        assert!(!dragging);
        let outcome = st.on_idle_pointer_up();
        assert_eq!(outcome, ReleaseOutcome::CleanClick);
        assert!(
            st.expanded,
            "Touch/click on idle pill MUST expand notch even when drag_aside_enabled=true"
        );
    }

    #[test]
    fn click_opens_notch_when_drag_aside_is_disabled() {
        let mut st = ShellState::new(Settings {
            click_to_open: true,
            drag_aside_enabled: false,
            ..Settings::default()
        });
        st.on_idle_pointer_down(960.0, 22.0);
        let outcome = st.on_idle_pointer_up();
        assert_eq!(outcome, ReleaseOutcome::CleanClick);
        assert!(
            st.expanded,
            "Click/tap MUST expand notch when drag_aside_enabled=false"
        );
    }

    #[test]
    fn quick_finance_parser_and_launchpad_filter_work() {
        let (k1, a1, n1) = parse_quick_finance_input("-25.000 kopi susu").unwrap();
        assert_eq!(k1, TxKind::Expense);
        assert_eq!(a1, 25_000);
        assert_eq!(n1, "kopi susu");

        let (k2, a2, n2) = parse_quick_finance_input("+150000 proyek").unwrap();
        assert_eq!(k2, TxKind::Income);
        assert_eq!(a2, 150_000);
        assert_eq!(n2, "proyek");

        let mut st = ShellState::new(Settings::default());
        st.launchpad_query = "term".to_string();
        let hits = st.filtered_launchpad_indices();
        assert_eq!(hits.len(), 1);
        assert_eq!(st.launcher_apps[hits[0]].name, "Terminal");
        assert_eq!(format_hsl_from_rgb(255, 0, 0), "hsl(0°, 100%, 50%)");
    }

    #[test]
    fn expanded_panel_auto_closes_on_hover_leave_even_when_click_to_open_enabled() {
        let mut st = ShellState::new(Settings {
            click_to_open: true,
            pinned: false,
            ..Settings::default()
        });
        st.set_expanded(true);
        assert!(st.expanded);

        // Mouse meninggalkan panel -> HARUS otomatis tertutup walau click_to_open=true!
        st.on_hover_leave();
        assert!(
            !st.expanded,
            "Expanded panel MUST auto-close on mouse leave even when click_to_open=true"
        );

        // Namun jika sedang mengetik input inline, jangan ditutup paksa
        st.set_expanded(true);
        st.inline_input = Some(InlineInputState::new(InlineInputMode::GuardAddDomain));
        st.on_hover_leave();
        assert!(st.expanded, "Must NOT auto-close while typing inline input");
    }

    #[test]
    fn external_drag_approach_auto_expands_files_drop_tray_even_in_thin_or_bloom_bar() {
        let mut st = ShellState::new(Settings {
            shape: NotchShape::Minimal,
            hidden_to_line: true,
            ..Settings::default()
        });
        assert!(!st.expanded);
        assert!(st.on_external_file_drag_approach());
        assert!(st.expanded);
        assert_eq!(st.active_page, NotchPage::Files);
        assert!(st.drop_tray_armed);
    }

    #[test]
    fn external_drag_cannot_expand_or_reset_home_while_notch_is_dragged_aside_holding() {
        let mut st = ShellState::new(Settings {
            shape: NotchShape::ThinNotch,
            click_to_open: true,
            drag_aside_enabled: true,
            drag_return_delay_ms: 2_000,
            ..Settings::default()
        });
        let home = RectF::new(848.0, 4.0, 224.0, 24.0);
        let work = RectF::new(0.0, 0.0, 1920.0, 1040.0);

        // User menggeser notch ke samping kanan-bawah untuk mengklik tab browser di belakangnya
        st.on_idle_pointer_down(960.0, 16.0);
        assert!(st.on_idle_pointer_move(1220.0, 66.0, home, work));
        assert_eq!(st.on_idle_pointer_up(), ReleaseOutcome::DragReleased);
        let offset_before = st.drag.offset_xy();
        assert!(offset_before.0 > 200.0, "Notch harus tergeser ke samping");

        // Saat fase Holding: trigger external drag TIDAK BOLEH membuka menu atau menarik notch balik
        assert!(
            !st.on_external_file_drag_approach(),
            "BUG: saat notch sedang digeser (Holding), tidak boleh memicu buka menu!"
        );
        assert!(!st.expanded, "Menu tidak boleh terbuka saat Holding");
        assert_eq!(
            st.drag.offset_xy(),
            offset_before,
            "Posisi geser notch tidak boleh di-reset paksa saat Holding"
        );

        // Masuk fase Returning -> juga tetap dilarang membuka menu
        st.drag.tick(2_000, false);
        assert!(!st.drag.can_expand_menu());
        assert!(
            !st.on_external_file_drag_approach(),
            "BUG: saat notch sedang Returning, tidak boleh memicu buka menu!"
        );
        assert!(!st.expanded);
    }

    #[test]
    fn launcher_pin_customization_controls_visible_apps() {
        let mut st = ShellState::new(Settings::default());
        assert_eq!(st.visible_launcher_indices().len(), 6);
        assert!(st.dispatch(UiAction::LauncherTogglePin(3))); // Terminal
        assert!(st.dispatch(UiAction::LauncherTogglePin(1))); // Calculator
        let vis = st.visible_launcher_indices();
        assert_eq!(vis, vec![3, 1]);
        assert!(st.is_launcher_app_pinned(3));
        assert!(!st.is_launcher_app_pinned(0));
    }

    #[test]
    fn clicking_idle_notch_during_prayer_speech_opens_worship_page_directly() {
        let mut st = ShellState::new(Settings {
            last_page: NotchPage::Home,
            ..Settings::default()
        });
        st.active_page = NotchPage::Home;
        st.dispatch(UiAction::CompanionTestPrayerReminder);
        assert!(!st.expanded);
        assert!(st.companion.speech.is_some());

        st.on_idle_pointer_down(960.0, 18.0);
        assert_eq!(st.on_idle_pointer_up(), ReleaseOutcome::CleanClick);
        assert!(st.expanded);
        assert_eq!(
            st.active_page,
            NotchPage::Worship,
            "Klik kapsul saat pengingat salat harus langsung membuka halaman Jadwal Salat"
        );
        assert!(st.companion.speech.is_none());
    }

    #[test]
    fn settings_guard_add_smartly_routes_domains_and_custom_keywords() {
        let mut st = ShellState::new(Settings::default());
        st.guard = GuardDoc::new(10_000, "2026-12-11");

        // Input berformat domain -> masuk daftar Domain Kustom (tab 0)
        st.settings_guard_input = "reddit.com".to_string();
        st.dispatch(UiAction::SettingsSubmitGuardAdd);
        assert_eq!(st.guard_list_filter, 0);
        assert!(st.guard.blocker.domains.contains(&"reddit.com".to_string()));

        // Input kata/frasa tanpa TLD -> otomatis masuk Kata Kunci (tab 1)
        st.settings_guard_input = "slot gacor".to_string();
        st.dispatch(UiAction::SettingsSubmitGuardAdd);
        assert_eq!(st.guard_list_filter, 1);
        assert!(st.guard.blocker.keywords.contains(&"slot gacor".to_string()));

        // Menghapus baris kata kunci kustom masuk cooldown 10 menit
        st.dispatch(UiAction::GuardRemoveVisibleRow(0));
        assert!(st
            .guard
            .blocker
            .pending
            .iter()
            .any(|p| p.op == crate::guard::PendingOp::RemoveKeyword
                && p.value.as_deref() == Some("slot gacor")));
    }

    #[test]
    fn idle_notch_morphs_to_bloom_after_idle_delay_and_wakes_on_interaction_new_song_note_or_reminder()
    {
        let mut st = ShellState::new(Settings {
            shape: NotchShape::ThinNotch,
            ..Settings::default()
        });
        assert_eq!(st.settings.idle_bloom_delay_secs, 120);
        st.music_playing = true;
        st.music_title = "Lagu Lama".to_string();
        st.music_artist = "Artis A".to_string();

        // Sebelum 120 detik -> tetap kapsul Notch
        assert!(!st.evaluate_idle_bloom_second(90, false));
        assert!(!st.idle_bloom_active);

        // Tepat 120 detik diam -> otomatis berubah menjadi Cahaya Bloom (spring target = 1.0)
        assert!(st.evaluate_idle_bloom_second(120, false));
        assert!(st.idle_bloom_active);
        assert!(st.is_bloom_visual_active());
        for _ in 0..45 {
            st.tick(16);
        }
        assert!(st.idle_bloom_spring.value > 0.95);

        // 1. Interaksi apa pun (input aktif) -> langsung kembali jadi Notch
        assert!(st.evaluate_idle_bloom_second(0, true));
        assert!(!st.idle_bloom_active);
        assert_eq!(st.idle_bloom_spring.target, 0.0);

        // 2. Masuk bloom lagi -> Lagu BARU diputar -> langsung kembali jadi Notch
        assert!(st.evaluate_idle_bloom_second(125, false));
        assert!(st.idle_bloom_active);
        st.music_title = "Lagu Baru Berbeda".to_string();
        assert!(st.evaluate_idle_bloom_second(126, false));
        assert!(!st.idle_bloom_active);

        // 3. Masuk bloom lagi -> Pengingat salat / companion speech muncul -> kembali jadi Notch
        assert!(st.evaluate_idle_bloom_second(130, false));
        assert!(st.idle_bloom_active);
        st.companion.trigger_water_reminder(Language::Id);
        assert!(st.evaluate_idle_bloom_second(131, false));
        assert!(!st.idle_bloom_active);
        st.companion.dismiss_speech();
        st.companion.speech_spring.snap(0.0);

        // 4. Masuk bloom lagi -> Catatan berubah / bertambah -> kembali jadi Notch
        assert!(st.evaluate_idle_bloom_second(135, false));
        assert!(st.idle_bloom_active);
        st.notes.add_quick_note("Ingat kirim file besok", 99_999);
        assert!(st.evaluate_idle_bloom_second(136, false));
        assert!(!st.idle_bloom_active);

        // 5. Cycle pengaturan delay auto-bloom
        assert!(st.dispatch(UiAction::CycleIdleBloomDelay));
        assert_eq!(st.settings.idle_bloom_delay_secs, 180);
        st.dispatch(UiAction::CycleIdleBloomDelay);
        assert_eq!(st.settings.idle_bloom_delay_secs, 300);
        st.dispatch(UiAction::CycleIdleBloomDelay);
        assert_eq!(st.settings.idle_bloom_delay_secs, 0);
        st.dispatch(UiAction::CycleIdleBloomDelay);
        assert_eq!(st.settings.idle_bloom_delay_secs, 60);
        st.dispatch(UiAction::CycleIdleBloomDelay);
        assert_eq!(st.settings.idle_bloom_delay_secs, 120);
    }

    #[test]
    fn bloom_beat_envelope_expands_and_contracts_smoothly_with_audio_peak() {
        let mut st = ShellState::new(Settings {
            shape: NotchShape::Minimal,
            hidden_to_line: true,
            ..Settings::default()
        });
        // Saat hening
        st.step_bloom_beat(0.0, 33);
        let quiet_geo = crate::layout::solve_idle_geometry(840.0, &st.settings, false, st.bloom_beat_level);

        // Hentakan bass/beat kuat
        for _ in 0..5 {
            st.step_bloom_beat(0.88, 33);
        }
        assert!(st.bloom_beat_level > 0.65, "Envelope beat harus naik responsif: {}", st.bloom_beat_level);
        let loud_geo = crate::layout::solve_idle_geometry(840.0, &st.settings, false, st.bloom_beat_level);
        assert!(
            loud_geo.primary.w - quiet_geo.primary.w >= 95.0,
            "Garis bloom harus memanjang signifikan mengikuti beat (quiet={}, loud={})",
            quiet_geo.primary.w,
            loud_geo.primary.w
        );

        // Lagu jeda -> meluruh memendek halus kembali
        for _ in 0..35 {
            st.step_bloom_beat(0.0, 33);
        }
        assert!(
            st.bloom_beat_level < 0.08,
            "Envelope beat harus memendek halus saat hening: {}",
            st.bloom_beat_level
        );
    }

    #[test]
    fn windows_toast_displays_in_notch_even_when_windows_banners_hidden() {
        let mut st = ShellState::new(Settings {
            hide_windows_banners: true,
            notif_windows_enabled: true,
            ..Settings::default()
        });
        // Masuk ke mode Auto-Idle Bloom terlebih dahulu
        st.idle_bloom_active = true;
        st.idle_bloom_spring.snap(1.0);

        // Backlog awal tidak boleh memicu popup spam
        let backlog = WindowsNotificationItem {
            id: 500,
            app_id: "Windows.Defender.SecurityCenter".into(),
            app_name: "Windows Security".into(),
            title: "Ringkasan".into(),
            body: "Aman".into(),
            arrival_unix_ms: 1_700_000_000_000,
            category: crate::notifications::WindowsNotifCategory::System,
            unread: true,
        };
        st.on_windows_notifications(vec![backlog], true);
        assert!(st.companion.speech.is_none());
        assert_eq!(st.unread_notifications, 0);

        // Notifikasi Windows baru masuk (saat ShowBanner=0 menyembunyikan toast Windows!)
        let fresh = WindowsNotificationItem {
            id: 501,
            app_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
            app_name: "WhatsApp".into(),
            title: "Rina".into(),
            body: "Sudah sampai?".into(),
            arrival_unix_ms: 1_700_000_020_000,
            category: crate::notifications::WindowsNotifCategory::Message,
            unread: true,
        };
        assert!(st.on_windows_notifications(vec![fresh], false));
        assert_eq!(st.unread_notifications, 1);
        assert!(!st.idle_bloom_active, "Notif Windows baru wajib membangunkan Auto-Idle Bloom");
        let speech = st.companion.speech.as_ref().expect("Notif Windows WAJIB muncul di Notch!");
        assert_eq!(speech.mood, crate::companion::CompanionMood::WindowsNotif);
        assert!(speech.text.contains("Rina"));

        // Mode Senyap mematikan popup tapi tetap menghitung unread
        st.companion.dismiss_speech();
        st.quiet_mode = true;
        let fresh2 = WindowsNotificationItem {
            id: 502,
            app_id: "com.squirrel.Discord.Discord".into(),
            app_name: "Discord".into(),
            title: "Tim Dev".into(),
            body: "Deploy siap".into(),
            arrival_unix_ms: 1_700_000_040_000,
            category: crate::notifications::WindowsNotifCategory::Message,
            unread: true,
        };
        st.on_windows_notifications(vec![fresh2], false);
        assert_eq!(st.unread_notifications, 2);
        assert!(st.companion.speech.is_none(), "Mode Senyap harus menahan popup");
    }

    #[test]
    fn long_windows_notif_preserves_full_text_brand_color_and_bloom_settings() {
        let mut st = ShellState::new(Settings::default());
        st.on_windows_notifications(Vec::new(), true);
        let long_msg = WindowsNotificationItem {
            id: 777,
            app_id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
            app_name: "WhatsApp".into(),
            title: "Rina".into(),
            body: "File desain revisi final sudah beres, yuk dicek dulu sebelum dikirim!".into(),
            arrival_unix_ms: 1_795_726_050_000,
            category: crate::notifications::WindowsNotifCategory::Message,
            unread: true,
        };
        assert!(st.on_windows_notifications(vec![long_msg], false));
        let sp = st.companion.speech.as_ref().expect("speech aktif");
        assert!(
            sp.text.chars().count() > 45,
            "Pesan panjang tidak boleh dipotong di 30 karakter: {}",
            sp.text
        );
        assert_eq!(sp.custom_accent_hex, Some(0x25D366));
        assert!(st.settings.notif_edge_bloom_enabled);
        assert!(st.dispatch(UiAction::CycleNotifEdgeBloomMode));
        assert_eq!(
            st.settings.notif_edge_bloom_mode,
            crate::settings::NotifBloomColorMode::Green
        );
        assert!(st.dispatch(UiAction::CycleNotifEdgeBloomIntensity));
        assert_eq!(st.settings.notif_edge_bloom_intensity, 100);
        assert!(st.dispatch(UiAction::ToggleNotifEdgeBloom));
        assert!(!st.settings.notif_edge_bloom_enabled);
    }

    #[test]
    fn lyrics_clock_advances_smoothly_hides_early_intro_and_respects_offset() {
        let mut st = ShellState::new(Settings::default());
        st.music_playing = true;
        st.music_title = "Hati-Hati di Jalan".into();
        st.music_artist = "Tulus".into();
        st.music_duration_ms = 242_000;
        st.music_position_ms = 2_000;
        st.lyrics_lines = vec![
            LyricLine { at_ms: 15_000, text: "Perjalanan membawamu".into() },
            LyricLine { at_ms: 19_500, text: "Bertemu denganku".into() },
            LyricLine { at_ms: 24_000, text: "Ku bertemu kamu".into() },
        ];
        st.lyrics_status = LyricsLoadStatus::Synced;
        st.lyric_slide.last_line.clear();
        st.lyric_slide.slide_t = 1.0;

        // Di masa intro 00:02 (13s sebelum baris 1): tidak boleh bocor baris 1 di idle ticker!
        assert_eq!(st.current_lyric_line(), None);
        assert_eq!(
            st.current_lyric_window(),
            (None, None, Some("Perjalanan membawamu"))
        );

        // Jam lagu lokal maju mulus saat musik bermain -> begitu masuk jendela baris 1, memicu slide!
        assert!(!st.advance_music_clock(5_000)); // 7_000 ms (masih intro)
        assert!(st.advance_music_clock(7_600)); // 14_600 ms -> effective 14_820 ms (+450 >= 15_000)
        assert_eq!(st.current_lyric_line(), Some("Perjalanan membawamu"));
        assert_eq!(st.lyric_slide.slide_t, 0.0);

        // Maju ke 19_100 ms -> effective 19_320 ms (masih baris 1), lalu offset +500 ms lompat ke baris 2!
        st.music_position_ms = 19_100;
        assert_eq!(st.current_lyric_line(), Some("Perjalanan membawamu"));
        st.dispatch(UiAction::LyricsOffsetDelta(500));
        assert_eq!(st.lyrics_offset_ms, 500);
        assert_eq!(st.current_lyric_line(), Some("Bertemu denganku"));

        // Ganti lagu -> lirik lama & offset wajib bersih seketika
        st.music_title = "Monokrom".into();
        st.clear_lyrics_for_new_song();
        assert!(st.lyrics_lines.is_empty());
        assert_eq!(st.lyrics_offset_ms, 0);
        assert_eq!(st.lyrics_status, LyricsLoadStatus::Loading);
        assert_eq!(st.lyrics_song_key, "Monokrom|Tulus");
    }

    #[test]
    fn shelf_and_clipboard_dispatch_supports_multi_item_pagination_and_transfer() {
        let mut st = ShellState::new(Settings::default());
        for i in 0..5 {
            st.shelf
                .push_path(std::path::Path::new(&format!("C:\\tmp\\doc_{i}.pdf")));
        }
        assert_eq!(st.shelf.items.len(), 5);
        assert_eq!(st.shelf_page, 0);
        st.dispatch(UiAction::ShelfPageDelta(1));
        assert_eq!(st.shelf_page, 1);
        // Hapus item terakhir hingga hanya tersisa 3 -> shelf_page wajib jepit balik ke 0!
        st.dispatch(UiAction::ShelfRemove(4));
        st.dispatch(UiAction::ShelfRemove(3));
        assert_eq!(st.shelf.items.len(), 3);
        assert_eq!(st.shelf_page, 0);

        // Kirim file dari Riwayat Clipboard ke Rak File
        st.clipboard.push_files(vec!["C:\\tmp\\baru.png".into()]);
        st.dispatch(UiAction::ClipboardSendToShelf(0));
        assert_eq!(st.shelf.items[0].name, "baru.png");

        // Toggle kartu kanan halaman Berkas (Riwayat Copy <-> Unduhan Live)
        assert_eq!(st.files_right_tab, 0);
        st.dispatch(UiAction::ToggleFilesRightTab);
        assert_eq!(st.files_right_tab, 1);
    }
}
