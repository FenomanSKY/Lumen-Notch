// [Diubah oleh Gemini - 2026-12-12] Tambah pengaturan Auto-Idle Bloom (`idle_bloom_delay_secs`) + 5 gaya UI Notif Minimalis & 5 filter granular

use crate::dock::{
    DesktopWidgetInstance, DesktopWidgetKind, DisplayProjectionMode, DockMaterial, WallpaperKind,
    WidgetSize,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Bentuk kapsul idle yang tampil di tepi atas layar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NotchShape {
    /// Kapsul OLED mengambang 8 dip dari tepi atas (default disetujui user).
    #[default]
    Floating,
    /// Notch Apple MacBook menyatu bezel atas dengan kuping cekung 4-busur + Live Wings.
    Attached,
    /// Garis bloom tipis ala Glass Island (6-8 dip, 0 menghalangi tab browser).
    Minimal,
    /// Dua kapsul terpisah kiri-kanan untuk status dan aksi cepat.
    DualNotch,
    /// Strip ramping 24 dip dengan dukungan Browser-Only & Glance.
    ThinNotch,
}

impl NotchShape {
    pub const ALL: [NotchShape; 5] = [
        NotchShape::Floating,
        NotchShape::Attached,
        NotchShape::Minimal,
        NotchShape::DualNotch,
        NotchShape::ThinNotch,
    ];
}

/// Material visual permukaan notch & kartu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceMaterial {
    #[default]
    AppleOled,
    LiquidGlass,
    Titanium,
}

impl SurfaceMaterial {
    pub const ALL: [SurfaceMaterial; 3] = [
        SurfaceMaterial::AppleOled,
        SurfaceMaterial::LiquidGlass,
        SurfaceMaterial::Titanium,
    ];
}

/// Tema warna global.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

/// Bahasa antarmuka yang didukung penuh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Id,
    En,
    Ms,
    Ar,
}

impl Language {
    pub const ALL: [Language; 4] = [Language::Id, Language::En, Language::Ms, Language::Ar];

    pub fn code(self) -> &'static str {
        match self {
            Language::Id => "id",
            Language::En => "en",
            Language::Ms => "ms",
            Language::Ar => "ar",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Language::Ar)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Language::Id => "Bahasa Indonesia",
            Language::En => "English",
            Language::Ms => "Bahasa Melayu",
            Language::Ar => "العربية",
        }
    }
}

/// Isi tiap slot pada kapsul idle (Kiri / Tengah / Kanan).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IdleSlot {
    Battery,
    Clock,
    Weather,
    CpuRam,
    Tasks,
    Prayer,
    Music,
    Notifications,
    PrivacyDots,
    None,
}

/// Sumber progres untuk Status Ring melingkar pada kapsul idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StatusRingSource {
    #[default]
    Battery,
    Water,
    Tasks,
    Pomodoro,
    None,
}

/// Jenis widget di dalam Beranda Melebar (Nook 5-slot, grid 29 sel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NookWidgetKind {
    ClockOrbit,
    NowPlaying,
    Weather,
    QuickActions,
    StreakPrayer,
    SystemTokens,
    CalendarNext,
    PomodoroMini,
    WaterTracker,
    FileShelfMini,
}

/// Konfigurasi satu slot Nook beserta bobot lebar sel (total seluruh slot <= 29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NookSlotConfig {
    pub kind: NookWidgetKind,
    pub cells: u8,
}

/// Delapan halaman terpadu yang menampung seluruh 23 fitur lama + fitur Fase 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NotchPage {
    #[default]
    Home,
    Music,
    Focus,
    Agenda,
    Worship,
    Files,
    Tools,
    System,
}

impl NotchPage {
    pub const ALL: [NotchPage; 8] = [
        NotchPage::Home,
        NotchPage::Music,
        NotchPage::Focus,
        NotchPage::Agenda,
        NotchPage::Worship,
        NotchPage::Files,
        NotchPage::Tools,
        NotchPage::System,
    ];

    pub fn index(self) -> usize {
        match self {
            NotchPage::Home => 0,
            NotchPage::Music => 1,
            NotchPage::Focus => 2,
            NotchPage::Agenda => 3,
            NotchPage::Worship => 4,
            NotchPage::Files => 5,
            NotchPage::Tools => 6,
            NotchPage::System => 7,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(NotchPage::Home)
    }
}

/// Gaya bar navigasi bawah panel terbuka (meniru gaya bersih Aya Notch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NavBarStyle {
    /// Baris ikon vektor monokrom dengan lingkaran biru lembut pada halaman aktif.
    #[default]
    Icons,
    /// Titik paginasi minimal dengan pil putih memanjang pada halaman aktif.
    Dots,
}

/// Posisi horizontal jangkar atas layar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum HorizontalAnchor {
    Left,
    #[default]
    Center,
    Right,
}

pub const DRAG_RETURN_MIN_MS: u32 = 2_000;
pub const DRAG_RETURN_DEFAULT_MS: u32 = 3_000;
pub const DRAG_RETURN_MAX_MS: u32 = 10_000;
pub const NOOK_MAX_CELLS: u8 = 29;
pub const NOOK_MAX_SLOTS: usize = 5;

/// Preset suara latar fokus prosedural 100% offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AmbientSoundKind {
    #[default]
    Off,
    Rain,
    BrownNoise,
    PinkNoise,
    Ocean,
}

impl AmbientSoundKind {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Rain,
            Self::Rain => Self::BrownNoise,
            Self::BrownNoise => Self::PinkNoise,
            Self::PinkNoise => Self::Ocean,
            Self::Ocean => Self::Off,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Off => "Mati",
            Self::Rain => "Hujan",
            Self::BrownNoise => "Brown",
            Self::PinkNoise => "Pink",
            Self::Ocean => "Ombak",
        }
    }
}

/// 7 nada notifikasi & pengingat prosedural buatan sendiri (clean-room).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TonePreset {
    #[default]
    Kristal,
    Tetes,
    Lonceng,
    Sinyal,
    Neon,
    Kalimba,
    AdzanChime,
}

impl TonePreset {
    pub fn next(self) -> Self {
        match self {
            Self::Kristal => Self::Tetes,
            Self::Tetes => Self::Lonceng,
            Self::Lonceng => Self::Sinyal,
            Self::Sinyal => Self::Neon,
            Self::Neon => Self::Kalimba,
            Self::Kalimba => Self::AdzanChime,
            Self::AdzanChime => Self::Kristal,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Kristal => "Kristal",
            Self::Tetes => "Tetes",
            Self::Lonceng => "Lonceng",
            Self::Sinyal => "Sinyal",
            Self::Neon => "Neon",
            Self::Kalimba => "Kalimba",
            Self::AdzanChime => "Nada Adzan",
        }
    }
}

/// 5 gaya tampilan notifikasi idle minimalis yang menyatu dengan kapsul idle OLED.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NotifUiStyle {
    /// 1 kapsul hitam OLED setinggi idle persis, melebar lembut seperlunya (default paling menyatu).
    #[default]
    InlineMinimal,
    /// Kapsul idle asli tetap utuh; muncul sayap mini terpisah di kanan kapsul.
    SideWing,
    /// Lebar kapsul hampir tidak berubah; ikon + teks super ringkas di dalam kapsul idle.
    MicroWhisper,
    /// Kiri menampilkan ikon + teks singkat, pembatas tipis, kanan tetap menampilkan jam & mata.
    SplitPill,
    /// Ultra-zen minimalis: hanya 1 titik warna halus + teks tenang + mata.
    PulseDot,
}

impl NotifUiStyle {
    pub const ALL: [NotifUiStyle; 5] = [
        NotifUiStyle::InlineMinimal,
        NotifUiStyle::SideWing,
        NotifUiStyle::MicroWhisper,
        NotifUiStyle::SplitPill,
        NotifUiStyle::PulseDot,
    ];

    pub fn label_id(self) -> &'static str {
        match self {
            Self::InlineMinimal => "Menyatu",
            Self::SideWing => "Sayap",
            Self::MicroWhisper => "Mikro",
            Self::SplitPill => "Terpisah",
            Self::PulseDot => "Titik",
        }
    }

    pub fn desc_id(self) -> &'static str {
        match self {
            Self::InlineMinimal => "1 kapsul OLED ringkas menyatu dengan tinggi idle",
            Self::SideWing => "Kapsul idle tetap utuh + sayap mini di samping kanan",
            Self::MicroWhisper => "Bisikan ultra-ringkas di dalam lebar kapsul idle",
            Self::SplitPill => "Notif di kiri | jam asli & mata tetap tampil di kanan",
            Self::PulseDot => "Titik warna tenang + teks minimalis tanpa ikon ramai",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::InlineMinimal => Self::SideWing,
            Self::SideWing => Self::MicroWhisper,
            Self::MicroWhisper => Self::SplitPill,
            Self::SplitPill => Self::PulseDot,
            Self::PulseDot => Self::InlineMinimal,
        }
    }
}

/// Mode tampilan Desktop Widget Standalone (draggable + snap-to-grid 16 DIP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DesktopWidgetMode {
    #[default]
    AllInOne,
    ClockPrayer,
    MusicStreak,
    SystemGuard,
}

impl DesktopWidgetMode {
    pub fn next(self) -> Self {
        match self {
            Self::AllInOne => Self::ClockPrayer,
            Self::ClockPrayer => Self::MusicStreak,
            Self::MusicStreak => Self::SystemGuard,
            Self::SystemGuard => Self::AllInOne,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::AllInOne => "Ringkas",
            Self::ClockPrayer => "Jam & Salat",
            Self::MusicStreak => "Musik & Streak",
            Self::SystemGuard => "Sistem & Guard",
        }
    }
}

/// 4 mode prompt AI BYOK setara `ask.rs` (Tanya / Ringkas / Rapikan / Terjemahkan).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AiPromptMode {
    #[default]
    Ask,
    Summarize,
    Polish,
    Translate,
}

impl AiPromptMode {
    pub fn next(self) -> Self {
        match self {
            Self::Ask => Self::Summarize,
            Self::Summarize => Self::Polish,
            Self::Polish => Self::Translate,
            Self::Translate => Self::Ask,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Ask => "Tanya",
            Self::Summarize => "Ringkas",
            Self::Polish => "Rapikan",
            Self::Translate => "Terjemah",
        }
    }

    pub fn system_instruction(self) -> &'static str {
        match self {
            Self::Ask => "Kamu asisten ringkas Lumen Notch. Jawab dalam bahasa pengguna, langsung ke inti, jelas, dan singkat tanpa basa-basi. Pakai teks biasa tanpa Markdown berat.",
            Self::Summarize => "Ringkas teks berikut menjadi 3 sampai 5 poin singkat dalam bahasa yang sama. Awali tiap poin dengan '- '. Jangan menambah fakta di luar teks.",
            Self::Polish => "Rapikan tulisan berikut: perbaiki ejaan, tata bahasa, dan tanda baca tanpa mengubah makna, nada, atau bahasanya. Keluarkan hanya teks hasil tanpa penjelasan.",
            Self::Translate => "Terjemahkan teks berikut secara alami: jika Indonesia terjemahkan ke Inggris; jika Inggris/Arab/Melayu terjemahkan ke Indonesia. Keluarkan hanya hasil terjemahan.",
        }
    }
}

/// Snap posisi widget melayang ke kisi 16 DIP agar rapi di desktop.
pub fn snap_to_grid_16(v: f32) -> f32 {
    (v / 16.0).round() * 16.0
}

/// Mode warna efek bloom tepi notch saat notifikasi masuk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum NotifBloomColorMode {
    /// Otomatis mengikuti warna khas aplikasi pengirim notif (WhatsApp hijau, Discord ungu, Telegram biru, dll.).
    #[default]
    AutoApp,
    Green,
    Blue,
    Purple,
    Amber,
    Rose,
}

impl NotifBloomColorMode {
    pub fn next(self) -> Self {
        match self {
            Self::AutoApp => Self::Green,
            Self::Green => Self::Blue,
            Self::Blue => Self::Purple,
            Self::Purple => Self::Amber,
            Self::Amber => Self::Rose,
            Self::Rose => Self::AutoApp,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::AutoApp => "Otomatis App",
            Self::Green => "Hijau",
            Self::Blue => "Biru",
            Self::Purple => "Ungu",
            Self::Amber => "Amber",
            Self::Rose => "Merah Muda",
        }
    }

    pub fn fixed_hex(self) -> Option<u32> {
        match self {
            Self::AutoApp => None,
            Self::Green => Some(0x30D158),
            Self::Blue => Some(0x0A84FF),
            Self::Purple => Some(0xBF5AF2),
            Self::Amber => Some(0xFF9F0A),
            Self::Rose => Some(0xFF375F),
        }
    }
}

/// Konfigurasi lengkap aplikasi (disimpan ke `%LOCALAPPDATA%\Lumen\settings.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub shape: NotchShape,
    /// Jika `true`, overlay diciutkan 1-klik ke mode Garis Bloom ala Glass Island
    /// sambil tetap mengingat `shape` sebelumnya agar bisa dipulihkan seketika.
    pub hidden_to_line: bool,
    pub material: SurfaceMaterial,
    pub theme: ThemeMode,
    pub language: Language,
    pub anchor: HorizontalAnchor,
    /// Opasitas permukaan (60..=100%).
    pub surface_opacity: u8,
    /// Skala UI (100, 115, 130, 150%).
    pub scale_percent: u16,
    /// Slot idle kiri/tengah/kanan (meniru gaya bersih 3-slot Aya + privasi kita).
    pub idle_left: IdleSlot,
    pub idle_center: IdleSlot,
    pub idle_right: IdleSlot,
    pub status_ring: StatusRingSource,
    /// Jeda waktu (ms) sebelum overlay yang ditarik ke samping kembali otomatis ke atas.
    pub drag_return_delay_ms: u32,
    pub drag_aside_enabled: bool,
    pub click_to_open: bool,
    pub fast_motion: bool,
    pub reduced_motion: bool,
    pub hide_in_fullscreen: bool,
    pub nav_always_visible: bool,
    pub nav_style: NavBarStyle,
    /// Jika `false` (default): pulau kompak ~472x192 dip ala Aya; jika `true`: Beranda Nook lebar 5-slot.
    pub nook_wide: bool,
    pub show_idle_blink: bool,
    pub show_startup_greeting: bool,
    /// Otomatis ubah kapsul idle menjadi garis cahaya bloom hijau setelah diam (detik; `0` = mati, bawaan `120` = 2 menit).
    pub idle_bloom_delay_secs: u32,
    pub notif_ui_style: NotifUiStyle,
    pub prayer_reminder_enabled: bool,
    pub notif_greeting_enabled: bool,
    pub notif_typing_care_enabled: bool,
    pub notif_music_enabled: bool,
    pub notif_wellness_battery_enabled: bool,
    pub notif_windows_enabled: bool,
    /// Efek cahaya bloom warna pada tepi notch saat notifikasi muncul.
    pub notif_edge_bloom_enabled: bool,
    /// Pilihan warna bloom tepi notif (`AutoApp` mengikuti warna aplikasi pengirim atau warna tetap).
    pub notif_edge_bloom_mode: NotifBloomColorMode,
    /// Intensitas pendar bloom tepi notifikasi (`25..=100%`, bawaan `75%`).
    pub notif_edge_bloom_intensity: u8,
    pub idle_lyrics_enabled: bool,
    pub pinned: bool,
    pub last_page: NotchPage,
    pub visible_pages: Vec<NotchPage>,
    pub nook_slots: Vec<NookSlotConfig>,
    // --- Fitur Lumen Notch & Suite Pro ala Aya (v2.1) ---
    pub hide_windows_banners: bool,
    pub guard_screen_time_enabled: bool,
    pub weather_live_enabled: bool,
    pub lyrics_enabled: bool,
    pub ambient_sound: AmbientSoundKind,
    pub tone_preset: TonePreset,
    pub adzan_audio_path: String,
    pub dock_enabled: bool,
    pub dock_magnify: bool,
    pub dock_hide_taskbar: bool,
    pub dock_material: DockMaterial,
    pub desktop_widget_enabled: bool,
    pub wallpaper_kind: WallpaperKind,
    // --- Fitur Flagship v2.1 (Autostart, Top Bar macOS, Widget Draggable, AI 4-Mode) ---
    pub start_with_windows: bool,
    pub topbar_enabled: bool,
    pub widget_mode: DesktopWidgetMode,
    pub widget_pos_x: Option<f32>,
    pub widget_pos_y: Option<f32>,
    pub sticky_pos_x: Option<f32>,
    pub sticky_pos_y: Option<f32>,
    pub ai_mode: AiPromptMode,
    pub ai_model_fast: bool,
    pub dock_pinned: Vec<String>,
    // --- Fitur Windows Pro Suite & Launcher Kustom (v2.2) ---
    pub launcher_pinned: Vec<String>,
    pub desktop_widgets: Vec<DesktopWidgetInstance>,
    pub caps_lock_hud_enabled: bool,
    pub wallpaper_grain: bool,
    pub wallpaper_auto_rotate_mins: u16,
    pub display_projection: DisplayProjectionMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shape: NotchShape::Floating,
            hidden_to_line: false,
            material: SurfaceMaterial::AppleOled,
            theme: ThemeMode::Dark,
            language: Language::Id,
            anchor: HorizontalAnchor::Center,
            surface_opacity: 99,
            scale_percent: 100,
            idle_left: IdleSlot::Battery,
            idle_center: IdleSlot::Clock,
            idle_right: IdleSlot::PrivacyDots,
            status_ring: StatusRingSource::Battery,
            drag_return_delay_ms: DRAG_RETURN_DEFAULT_MS,
            drag_aside_enabled: true,
            click_to_open: false,
            fast_motion: false,
            reduced_motion: false,
            hide_in_fullscreen: false,
            nav_always_visible: true,
            nav_style: NavBarStyle::Icons,
            nook_wide: false,
            show_idle_blink: true,
            show_startup_greeting: true,
            idle_bloom_delay_secs: 120,
            notif_ui_style: NotifUiStyle::InlineMinimal,
            prayer_reminder_enabled: true,
            notif_greeting_enabled: true,
            notif_typing_care_enabled: true,
            notif_music_enabled: true,
            notif_wellness_battery_enabled: true,
            notif_windows_enabled: true,
            notif_edge_bloom_enabled: true,
            notif_edge_bloom_mode: NotifBloomColorMode::AutoApp,
            notif_edge_bloom_intensity: 75,
            idle_lyrics_enabled: true,
            pinned: false,
            last_page: NotchPage::Home,
            visible_pages: NotchPage::ALL.to_vec(),
            nook_slots: vec![
                NookSlotConfig { kind: NookWidgetKind::ClockOrbit, cells: 6 },
                NookSlotConfig { kind: NookWidgetKind::NowPlaying, cells: 9 },
                NookSlotConfig { kind: NookWidgetKind::Weather, cells: 5 },
                NookSlotConfig { kind: NookWidgetKind::QuickActions, cells: 5 },
                NookSlotConfig { kind: NookWidgetKind::StreakPrayer, cells: 4 },
            ],
            hide_windows_banners: false,
            guard_screen_time_enabled: true,
            weather_live_enabled: false,
            lyrics_enabled: false,
            ambient_sound: AmbientSoundKind::Off,
            tone_preset: TonePreset::Kristal,
            adzan_audio_path: String::new(),
            dock_enabled: false,
            dock_magnify: true,
            dock_hide_taskbar: false,
            dock_material: DockMaterial::LiquidGlass,
            desktop_widget_enabled: false,
            wallpaper_kind: WallpaperKind::AuroraObsidian,
            start_with_windows: false,
            topbar_enabled: false,
            widget_mode: DesktopWidgetMode::AllInOne,
            widget_pos_x: None,
            widget_pos_y: None,
            sticky_pos_x: None,
            sticky_pos_y: None,
            ai_mode: AiPromptMode::Ask,
            ai_model_fast: true,
            dock_pinned: Vec::new(),
            launcher_pinned: Vec::new(),
            desktop_widgets: Vec::new(),
            caps_lock_hud_enabled: true,
            wallpaper_grain: true,
            wallpaper_auto_rotate_mins: 0,
            display_projection: DisplayProjectionMode::Extend,
        }
    }
}

/// Bundel ekspor/impor tata letak Pro (Dock + Top Bar + Multi-Widget + Wallpaper).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProLayoutBundle {
    pub dock_enabled: bool,
    pub dock_magnify: bool,
    pub dock_material: DockMaterial,
    pub dock_pinned: Vec<String>,
    pub topbar_enabled: bool,
    pub launcher_pinned: Vec<String>,
    pub desktop_widgets: Vec<DesktopWidgetInstance>,
    pub wallpaper_kind: WallpaperKind,
    pub wallpaper_grain: bool,
}

impl Default for ProLayoutBundle {
    fn default() -> Self {
        Self {
            dock_enabled: false,
            dock_magnify: true,
            dock_material: DockMaterial::LiquidGlass,
            dock_pinned: Vec::new(),
            topbar_enabled: false,
            launcher_pinned: Vec::new(),
            desktop_widgets: Vec::new(),
            wallpaper_kind: WallpaperKind::AuroraObsidian,
            wallpaper_grain: true,
        }
    }
}

impl Settings {
    /// Bentuk efektif yang dirender sekarang (mempertimbangkan shortcut `hidden_to_line`).
    pub fn effective_shape(&self) -> NotchShape {
        if self.hidden_to_line {
            NotchShape::Minimal
        } else {
            self.shape
        }
    }

    /// Toggle 1-klik antara mode Garis Bloom ala Glass Island dan bentuk overlay aktif sebelumnya.
    pub fn toggle_hide_to_line(&mut self) -> bool {
        self.hidden_to_line = !self.hidden_to_line;
        self.hidden_to_line
    }

    /// Menormalisasi semua angka konfigurasi ke rentang aman agar tidak pernah menyebabkan bug render.
    pub fn sanitize(&mut self) {
        self.surface_opacity = self.surface_opacity.clamp(60, 100);
        self.scale_percent = match self.scale_percent {
            0..=107 => 100,
            108..=122 => 115,
            123..=140 => 130,
            _ => 150,
        };
        self.drag_return_delay_ms = self
            .drag_return_delay_ms
            .clamp(DRAG_RETURN_MIN_MS, DRAG_RETURN_MAX_MS);
        if self.idle_bloom_delay_secs > 0 {
            self.idle_bloom_delay_secs = self.idle_bloom_delay_secs.clamp(30, 600);
        }
        self.notif_edge_bloom_intensity = self.notif_edge_bloom_intensity.clamp(25, 100);

        if self.visible_pages.is_empty() {
            self.visible_pages = vec![NotchPage::Home];
        }
        if !self.visible_pages.contains(&self.last_page) {
            self.last_page = self.visible_pages[0];
        }

        self.nook_slots.retain(|slot| slot.cells > 0);
        self.nook_slots.truncate(NOOK_MAX_SLOTS);
        if self.nook_slots.is_empty() {
            self.nook_slots = Self::default().nook_slots;
        }
        // Pastikan total sel tidak melebihi batas 29 sel.
        let mut remaining = NOOK_MAX_CELLS;
        for slot in &mut self.nook_slots {
            if remaining == 0 {
                slot.cells = 0;
            } else {
                slot.cells = slot.cells.min(remaining);
                remaining = remaining.saturating_sub(slot.cells);
            }
        }
        self.nook_slots.retain(|slot| slot.cells > 0);

        // Migrasi halus dari satu widget lama ke multi-widget bila pengguna sudah menyalakannya.
        if self.desktop_widget_enabled && self.desktop_widgets.is_empty() {
            let kind = match self.widget_mode {
                DesktopWidgetMode::AllInOne | DesktopWidgetMode::ClockPrayer => DesktopWidgetKind::Clock,
                DesktopWidgetMode::MusicStreak => DesktopWidgetKind::Music,
                DesktopWidgetMode::SystemGuard => DesktopWidgetKind::System,
            };
            self.desktop_widgets.push(DesktopWidgetInstance {
                id: 1,
                kind,
                x_dip: self.widget_pos_x.unwrap_or(1088.0),
                y_dip: self.widget_pos_y.unwrap_or(48.0),
                size: WidgetSize::Medium,
                always_on_top: true,
            });
        }
        // Pastikan ID unik & jumlah widget simultan maksimal 6 agar ringan di desktop
        let mut next_id = 1u32;
        for w in &mut self.desktop_widgets {
            if w.id == 0 {
                w.id = next_id;
            }
            next_id = next_id.max(w.id.saturating_add(1));
        }
        self.desktop_widgets.truncate(6);
        self.desktop_widget_enabled = !self.desktop_widgets.is_empty();
    }

    /// Menyalakan atau mematikan satu jenis Desktop Widget (mendukung banyak widget sekaligus).
    pub fn toggle_desktop_widget_kind(&mut self, kind: DesktopWidgetKind) -> bool {
        if let Some(pos) = self.desktop_widgets.iter().position(|w| w.kind == kind) {
            self.desktop_widgets.remove(pos);
            self.desktop_widget_enabled = !self.desktop_widgets.is_empty();
            return false;
        }
        if self.desktop_widgets.len() >= 6 {
            self.desktop_widgets.remove(0);
        }
        let next_id = self
            .desktop_widgets
            .iter()
            .map(|w| w.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let idx = self.desktop_widgets.len() as f32;
        let col = (idx as usize / 3) as f32;
        let row = (idx as usize % 3) as f32;
        let x_dip = snap_to_grid_16(960.0 - col * 288.0).max(32.0);
        let y_dip = snap_to_grid_16(48.0 + row * 160.0);
        self.desktop_widgets.push(DesktopWidgetInstance {
            id: next_id,
            kind,
            x_dip,
            y_dip,
            size: WidgetSize::Medium,
            always_on_top: true,
        });
        self.desktop_widget_enabled = true;
        true
    }

    pub fn remove_desktop_widget(&mut self, id: u32) -> bool {
        let before = self.desktop_widgets.len();
        self.desktop_widgets.retain(|w| w.id != id);
        self.desktop_widget_enabled = !self.desktop_widgets.is_empty();
        self.desktop_widgets.len() != before
    }

    pub fn cycle_desktop_widget_size(&mut self, id: u32) -> bool {
        if let Some(w) = self.desktop_widgets.iter_mut().find(|w| w.id == id) {
            w.size = w.size.next();
            return true;
        }
        false
    }

    pub fn export_pro_layout_json(&self) -> Result<String, serde_json::Error> {
        let bundle = ProLayoutBundle {
            dock_enabled: self.dock_enabled,
            dock_magnify: self.dock_magnify,
            dock_material: self.dock_material,
            dock_pinned: self.dock_pinned.clone(),
            topbar_enabled: self.topbar_enabled,
            launcher_pinned: self.launcher_pinned.clone(),
            desktop_widgets: self.desktop_widgets.clone(),
            wallpaper_kind: self.wallpaper_kind,
            wallpaper_grain: self.wallpaper_grain,
        };
        serde_json::to_string_pretty(&bundle)
    }

    pub fn import_pro_layout_json(&mut self, raw: &str) -> Result<usize, String> {
        let bundle: ProLayoutBundle =
            serde_json::from_str(raw).map_err(|e| format!("Format tata letak tidak valid: {e}"))?;
        self.dock_enabled = bundle.dock_enabled;
        self.dock_magnify = bundle.dock_magnify;
        self.dock_material = bundle.dock_material;
        self.dock_pinned = bundle.dock_pinned;
        self.topbar_enabled = bundle.topbar_enabled;
        self.launcher_pinned = bundle.launcher_pinned;
        self.desktop_widgets = bundle.desktop_widgets;
        self.wallpaper_kind = bundle.wallpaper_kind;
        self.wallpaper_grain = bundle.wallpaper_grain;
        self.desktop_widget_enabled = !self.desktop_widgets.is_empty();
        self.sanitize();
        Ok(self.desktop_widgets.len())
    }

    pub fn from_json_str(raw: &str) -> Self {
        let mut parsed: Self = serde_json::from_str(raw).unwrap_or_default();
        parsed.sanitize();
        parsed
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn default_config_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen").join("settings.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => Self::from_json_str(&raw),
            Err(_) => Self::default(),
        }
    }

    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut clean = self.clone();
        clean.sanitize();
        let json = clean
            .to_json_pretty()
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json.as_bytes())?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_match_approved_spec() {
        let cfg = Settings::default();
        assert_eq!(cfg.shape, NotchShape::Floating);
        assert_eq!(cfg.material, SurfaceMaterial::AppleOled);
        assert_eq!(cfg.theme, ThemeMode::Dark);
        assert_eq!(cfg.language, Language::Id);
        assert_eq!(cfg.drag_return_delay_ms, 3_000);
        assert!(!cfg.hidden_to_line);
        assert!(cfg.drag_aside_enabled);
        assert_eq!(cfg.effective_shape(), NotchShape::Floating);
        let total_cells: u8 = cfg.nook_slots.iter().map(|s| s.cells).sum();
        assert_eq!(total_cells, NOOK_MAX_CELLS);
        assert_eq!(cfg.nook_slots.len(), NOOK_MAX_SLOTS);
    }

    #[test]
    fn toggle_hide_to_line_preserves_original_shape() {
        let mut cfg = Settings {
            shape: NotchShape::Attached,
            ..Settings::default()
        };
        assert_eq!(cfg.effective_shape(), NotchShape::Attached);

        assert!(cfg.toggle_hide_to_line());
        assert_eq!(cfg.effective_shape(), NotchShape::Minimal);
        assert_eq!(cfg.shape, NotchShape::Attached);

        assert!(!cfg.toggle_hide_to_line());
        assert_eq!(cfg.effective_shape(), NotchShape::Attached);
    }

    #[test]
    fn corrupted_or_out_of_range_json_sanitizes_safely() {
        let bad = Settings::from_json_str("{not valid json!!!");
        assert_eq!(bad, Settings::default());

        let partial = Settings::from_json_str(
            r#"{
                "surface_opacity": 10,
                "scale_percent": 999,
                "drag_return_delay_ms": 500,
                "nook_slots": [
                    {"kind": "clock-orbit", "cells": 20},
                    {"kind": "now-playing", "cells": 20}
                ]
            }"#,
        );
        assert_eq!(partial.surface_opacity, 60);
        assert_eq!(partial.scale_percent, 150);
        assert_eq!(partial.drag_return_delay_ms, DRAG_RETURN_MIN_MS);
        let sum: u8 = partial.nook_slots.iter().map(|s| s.cells).sum();
        assert!(sum <= NOOK_MAX_CELLS);
    }

    #[test]
    fn save_and_reload_roundtrip() {
        let dir = std::env::temp_dir().join("lumen_v3_settings_test");
        let path = dir.join("settings.json");
        let cfg = Settings {
            shape: NotchShape::Attached,
            hidden_to_line: true,
            drag_return_delay_ms: 4_500,
            language: Language::En,
            ..Settings::default()
        };
        cfg.save_atomic(&path).expect("save settings");
        let loaded = Settings::load_or_default(&path);
        assert_eq!(loaded.shape, NotchShape::Attached);
        assert!(loaded.hidden_to_line);
        assert_eq!(loaded.drag_return_delay_ms, 4_500);
        assert_eq!(loaded.language, Language::En);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn multi_widget_toggle_and_layout_export_import_roundtrip() {
        let mut cfg = Settings::default();
        assert!(cfg.toggle_desktop_widget_kind(DesktopWidgetKind::Clock));
        assert!(cfg.toggle_desktop_widget_kind(DesktopWidgetKind::Music));
        assert!(cfg.toggle_desktop_widget_kind(DesktopWidgetKind::Water));
        assert_eq!(cfg.desktop_widgets.len(), 3);
        assert!(cfg.desktop_widget_enabled);

        let id0 = cfg.desktop_widgets[0].id;
        assert!(cfg.cycle_desktop_widget_size(id0));
        assert_eq!(cfg.desktop_widgets[0].size, WidgetSize::Large);

        let exported = cfg.export_pro_layout_json().expect("export layout");
        let mut fresh = Settings::default();
        let count = fresh.import_pro_layout_json(&exported).expect("import layout");
        assert_eq!(count, 3);
        assert_eq!(fresh.desktop_widgets[1].kind, DesktopWidgetKind::Music);
        assert!(fresh.remove_desktop_widget(id0));
        assert_eq!(fresh.desktop_widgets.len(), 2);
    }
}
