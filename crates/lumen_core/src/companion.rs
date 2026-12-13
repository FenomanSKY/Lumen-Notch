// [Diubah oleh Gemini - 2026-12-11] Mesin Living Idle Companion (6 kondisi: Idle/Scroll/Ketik/Musik/Meeting/Salat + napas organik, eye-tracking kursor, reaksi scroll, wink, sleepy z & wake surprise)

use crate::notifications::{app_brand_color_for_context, resolve_display_app_label};
use crate::physics::{Spring1D, SpringConfig};
use crate::prayer::{format_hm, PrayerName, PrayerSchedule};
use crate::settings::{Language, NotchPage};
use chrono::{NaiveDate, NaiveTime, Timelike};
use std::f32::consts::{PI, TAU};

const BLINK_SINGLE_MS: u32 = 220;
const BLINK_DOUBLE_MS: u32 = 460;
const IDLE_CHAT_INTERVAL_SECS: u32 = 180;
const TYPING_CARE_INTERVAL_SECS: u32 = 900; // 15 menit mengetik intens -> bisikan napas singkat
const SCROLL_CARE_INTERVAL_SECS: u32 = 90; // 90 detik cuma scroll terus -> bisikan ramah singkat

/// Kondisi aktivitas lapangan laptop pengguna (100% lokal, tanpa keylogger).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivityContext {
    #[default]
    Active,
    /// Laptop sedang diam tidak diapa-apain (>= 45 detik tanpa input).
    IdleAway,
    /// Pengguna sedang cuma scroll-scroll layar santai (wheel mouse aktif).
    Scrolling,
    /// Pengguna sedang aktif mengetik / bekerja intens.
    Typing,
    /// Sedang mendengarkan musik (GSMTC aktif).
    Music,
    /// Kamera atau mikrofon sedang aktif (rapat/kelas/panggilan -> mode sopan otomatis).
    Meeting,
}

/// Ekspresi mata hidup di kapsul idle notch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EyeExpression {
    #[default]
    Normal,
    LookLeft,
    LookRight,
    /// Mata menoleh sedikit ke bawah saat pengguna sedang mengetik.
    FocusDown,
    /// Mata mengikuti arah guliran roda mouse saat pengguna cuma scroll layar.
    ScrollWatch,
    /// Kedip sebelah mata yang hidup & ramah sesekali saat idle.
    Wink,
    /// Kaget bangun sesaat saat dibangunkan dari kondisi mengantuk (`Sleepy`).
    Surprised,
    /// Mata senyum hangat `^ ^`.
    Happy,
    /// Mata tenang saat momen salat.
    Pray,
    /// Mata segar saat pengingat minum/istirahat mata.
    Hydrate,
    /// Mata ceria ikut irama musik.
    MusicGroove,
    /// Kelopak setengah turun saat idle lama atau larut malam.
    Sleepy,
}

/// Jenis momen notifikasi/obrolan yang menentukan ikon mikro & aksen halus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionMood {
    Greeting,
    PrayerApproaching,
    PrayerNow,
    TypingCare,
    ScrollCare,
    MusicNow,
    Hydration,
    EyeRest,
    Pomodoro,
    BatteryLow,
    WindowsNotif,
}

/// Nada lembut sekali-putar yang diminta companion kepada layer Win32/Audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionChime {
    Adzan,
    SoftReminder,
}

/// Konten notifikasi singkat yang menyatu dengan kapsul idle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionSpeech {
    pub mood: CompanionMood,
    /// Teks ringkas 2–4 kata untuk gaya `InlineMinimal`, `SplitPill`, `PulseDot`.
    pub text: String,
    /// Teks ultra-ringkas 1–2 kata untuk gaya `MicroWhisper` & `SideWing`.
    pub micro_text: String,
    /// Label waktu/status mungil (opsional, mis. `"17:58"` atau `"20s"`).
    pub badge: Option<String>,
    /// Warna aksen merek aplikasi pengirim notif (mis. WhatsApp `#25D366`, Discord `#5865F2`) untuk efek bloom tepi notch.
    pub custom_accent_hex: Option<u32>,
    pub target_page: Option<NotchPage>,
    pub remaining_secs: u16,
    pub total_secs: u16,
}

/// Konteks 1-detik kondisi lapangan yang dikirim ke `CompanionState::tick_second`.
#[derive(Debug, Clone, Copy)]
pub struct CompanionTickCtx<'a> {
    pub date: NaiveDate,
    pub time: NaiveTime,
    pub schedule: PrayerSchedule,
    pub language: Language,
    pub expanded: bool,
    pub dragging_or_holding: bool,
    pub music_playing: bool,
    pub music_title: &'a str,
    pub cam_active: bool,
    pub mic_active: bool,
    pub user_idle_secs: u32,
    pub input_active_this_sec: bool,
    pub quiet_mode: bool,
    pub idle_anim_enabled: bool,
    pub prayer_reminder_enabled: bool,
    pub notif_greeting_enabled: bool,
    pub notif_typing_care_enabled: bool,
    pub notif_music_enabled: bool,
    pub notif_wellness_battery_enabled: bool,
    pub battery_pct: u8,
    pub battery_charging: bool,
    pub water_pct: u8,
    pub eye20_just_triggered: bool,
    pub pomodoro_focus_just_completed: bool,
}

/// State runtime Companion (deterministik, 0% CPU saat diam di antara kedipan/notifikasi).
#[derive(Debug, Clone)]
pub struct CompanionState {
    pub activity: ActivityContext,
    pub expression: EyeExpression,
    pub blink_openness: f32,
    pub blink_anim_ms: u32,
    pub double_blink: bool,
    pub blink_count: u32,
    pub secs_until_blink: u16,
    pub look_remaining_secs: u16,
    pub secs_since_idle_chat: u32,
    pub typing_streak_secs: u32,
    pub last_announced_track: String,
    pub speech: Option<CompanionSpeech>,
    pub speech_spring: Spring1D,
    pub speech_reveal: f32,
    pub last_prayer_date: String,
    pub reminded_approaching_mask: u8,
    pub reminded_now_mask: u8,
    pub reminded_water_hour: Option<u32>,
    pub reminded_low_battery: bool,
    pub chat_cycle: usize,
    pub pending_chime: Option<CompanionChime>,
    // --- Living Idle Engine (napas mikro, eye-tracking kursor, reaksi scroll, sleepy z & bangun kaget) ---
    pub breath_phase: f32,
    pub gaze_x: f32,
    pub gaze_y: f32,
    target_gaze_x: f32,
    target_gaze_y: f32,
    pub scroll_kick_y: f32,
    pub scroll_streak_secs: u32,
    scroll_events_this_sec: u16,
    secs_since_scroll: u16,
    pub drowsy_level: f32,
    pub sleep_z_phase: f32,
    pub wake_surprise_ms: u32,
    pub happy_bounce_ms: u32,
}

impl Default for CompanionState {
    fn default() -> Self {
        Self::new(false, NaiveTime::from_hms_opt(9, 0, 0).unwrap(), Language::Id)
    }
}

impl CompanionState {
    pub fn new(show_startup_greeting: bool, now_time: NaiveTime, lang: Language) -> Self {
        let mut st = Self {
            activity: ActivityContext::Active,
            expression: EyeExpression::Normal,
            blink_openness: 1.0,
            blink_anim_ms: 0,
            double_blink: false,
            blink_count: 0,
            secs_until_blink: 4,
            look_remaining_secs: 0,
            secs_since_idle_chat: 0,
            typing_streak_secs: 0,
            last_announced_track: String::new(),
            speech: None,
            speech_spring: Spring1D::new(0.0),
            speech_reveal: 0.0,
            last_prayer_date: String::new(),
            reminded_approaching_mask: 0,
            reminded_now_mask: 0,
            reminded_water_hour: None,
            reminded_low_battery: false,
            chat_cycle: 0,
            pending_chime: None,
            breath_phase: 0.0,
            gaze_x: 0.0,
            gaze_y: 0.0,
            target_gaze_x: 0.0,
            target_gaze_y: 0.0,
            scroll_kick_y: 0.0,
            scroll_streak_secs: 0,
            scroll_events_this_sec: 0,
            secs_since_scroll: 99,
            drowsy_level: 0.0,
            sleep_z_phase: 0.0,
            wake_surprise_ms: 0,
            happy_bounce_ms: 0,
        };
        if show_startup_greeting {
            st.trigger_greeting(now_time, lang);
        }
        st
    }

    pub fn is_speaking(&self) -> bool {
        self.speech.is_some() || self.speech_spring.value > 0.02
    }

    pub fn take_pending_chime(&mut self) -> Option<CompanionChime> {
        self.pending_chime.take()
    }

    #[allow(clippy::too_many_arguments)]
    fn show_speech(
        &mut self,
        mood: CompanionMood,
        text: String,
        micro_text: String,
        badge: Option<String>,
        target_page: Option<NotchPage>,
        duration_secs: u16,
        expression: EyeExpression,
    ) {
        self.speech = Some(CompanionSpeech {
            mood,
            text,
            micro_text,
            badge,
            custom_accent_hex: None,
            target_page,
            remaining_secs: duration_secs,
            total_secs: duration_secs.max(1),
        });
        self.expression = expression;
        self.speech_spring.set_target(1.0);
        self.speech_reveal = 0.0;
        self.secs_since_idle_chat = 0;
    }

    /// Sapaan ringkas & hangat sadar waktu (`2–3 kata`, tidak bertele-tele).
    pub fn trigger_greeting(&mut self, now_time: NaiveTime, lang: Language) {
        let hour = now_time.hour();
        let (text, micro, expr) = match (lang, hour) {
            (Language::En, 4..=10) => ("Hi! Good morning", "Hi! Morning", EyeExpression::Happy),
            (Language::En, 11..=14) => ("Hi! Keep it up", "Hi! Focus", EyeExpression::Happy),
            (Language::En, 15..=17) => ("Hi! Calm afternoon", "Hi! Chill", EyeExpression::Happy),
            (Language::En, 18..=22) => ("Hi! Take it easy", "Hi! Evening", EyeExpression::Happy),
            (Language::En, _) => ("Hi! Get some rest", "Rest soon", EyeExpression::Sleepy),
            (_, 4..=10) => ("Hi! Selamat pagi", "Hi! Pagi", EyeExpression::Happy),
            (_, 11..=14) => ("Hi! Semangat ya", "Hi! Fokus", EyeExpression::Happy),
            (_, 15..=17) => ("Hi! Sore tenang", "Hi! Santai", EyeExpression::Happy),
            (_, 18..=22) => ("Hi! Tetap santai", "Hi! Malam", EyeExpression::Happy),
            (_, _) => ("Hi! Istirahat yuk", "Tidur yuk", EyeExpression::Sleepy),
        };
        self.show_speech(
            CompanionMood::Greeting,
            text.to_string(),
            micro.to_string(),
            None,
            None,
            5,
            expr,
        );
    }

    /// Sapaan singkat saat laptop idle tidak diapa-apain.
    pub fn trigger_idle_chat(&mut self, lang: Language) {
        let lines: &[(&str, &str)] = match lang {
            Language::En => &[
                ("Hi! Still there?", "Hi! Here?"),
                ("Take a quick breath", "Breathe"),
                ("Stretch a bit?", "Stretch"),
            ],
            _ => &[
                ("Hi! Masih di situ?", "Hi! Halo"),
                ("Tarik napas dulu", "Napas yuk"),
                ("Regangkan bahu yuk", "Rehat yuk"),
            ],
        };
        let (text, micro) = lines[self.chat_cycle % lines.len()];
        self.chat_cycle = self.chat_cycle.wrapping_add(1);
        self.show_speech(
            CompanionMood::Greeting,
            text.to_string(),
            micro.to_string(),
            None,
            None,
            5,
            EyeExpression::Happy,
        );
    }

    /// Pengingat salat ringkas & akrab (ikon Masjid + nama salat + jam, tanpa kalimat panjang).
    pub fn trigger_prayer_reminder(
        &mut self,
        name: PrayerName,
        target_min: u16,
        approaching_mins: Option<u16>,
        lang: Language,
        quiet_mode: bool,
    ) {
        let hm = format_hm(target_min);
        let label = name.label();
        if let Some(mins) = approaching_mins {
            let (text, micro) = match lang {
                Language::En => (format!("{mins}m to {label}"), format!("{mins}m {label}")),
                _ => (format!("{mins}m lagi {label}"), format!("{mins}m {label}")),
            };
            self.show_speech(
                CompanionMood::PrayerApproaching,
                text,
                micro,
                Some(hm),
                Some(NotchPage::Worship),
                10,
                EyeExpression::Pray,
            );
            if !quiet_mode {
                self.pending_chime = Some(CompanionChime::SoftReminder);
            }
        } else {
            let (text, micro) = match lang {
                Language::En => (format!("Time for {label}"), format!("{label} {hm}")),
                _ => (format!("Waktunya {label}"), format!("{label} {hm}")),
            };
            self.show_speech(
                CompanionMood::PrayerNow,
                text,
                micro,
                Some(hm),
                Some(NotchPage::Worship),
                18,
                EyeExpression::Pray,
            );
            if !quiet_mode {
                self.pending_chime = Some(CompanionChime::Adzan);
            }
        }
    }

    /// Pengingat lembut saat pengguna aktif mengetik terus-menerus.
    pub fn trigger_typing_care(&mut self, lang: Language) {
        let (text, micro) = match lang {
            Language::En => ("Deep focus · breathe", "Breathe"),
            _ => ("Fokus mantap · rehat?", "Rehat yuk"),
        };
        self.show_speech(
            CompanionMood::TypingCare,
            text.to_string(),
            micro.to_string(),
            None,
            Some(NotchPage::Focus),
            5,
            EyeExpression::FocusDown,
        );
    }

    /// Bisikan singkat & hangat saat pengguna cuma scroll terus menerus di layar.
    pub fn trigger_scroll_care(&mut self, lang: Language) {
        let lines: &[(&str, &str)] = match lang {
            Language::En => &[
                ("Scrolling chill?", "Chill?"),
                ("Rest eyes a bit", "Rest eyes"),
            ],
            _ => &[
                ("Scroll santai yuk", "Santai yuk"),
                ("Rehat mata dulu", "Rehat mata"),
            ],
        };
        let (text, micro) = lines[self.chat_cycle % lines.len()];
        self.chat_cycle = self.chat_cycle.wrapping_add(1);
        self.happy_bounce_ms = 380;
        self.show_speech(
            CompanionMood::ScrollCare,
            text.to_string(),
            micro.to_string(),
            None,
            None,
            5,
            EyeExpression::Wink,
        );
    }

    /// Bisikan singkat saat lagu baru mulai diputar.
    pub fn trigger_music_whisper(&mut self, title: &str) {
        let clean = title.trim();
        if clean.is_empty() || clean.eq_ignore_ascii_case("tidak ada media aktif") {
            return;
        }
        let short_t = truncate_chars(clean, 19);
        let micro_t = truncate_chars(clean, 13);
        self.show_speech(
            CompanionMood::MusicNow,
            short_t,
            micro_t,
            None,
            Some(NotchPage::Music),
            4,
            EyeExpression::MusicGroove,
        );
    }

    pub fn trigger_water_reminder(&mut self, lang: Language) {
        let (text, micro) = match lang {
            Language::En => ("Sip some water", "Drink up"),
            _ => ("Minum air yuk", "Minum yuk"),
        };
        self.show_speech(
            CompanionMood::Hydration,
            text.to_string(),
            micro.to_string(),
            Some("+250".to_string()),
            Some(NotchPage::Worship),
            7,
            EyeExpression::Hydrate,
        );
    }

    pub fn trigger_eye_rest_reminder(&mut self, lang: Language) {
        let (text, micro) = match lang {
            Language::En => ("Rest eyes 20s", "Eyes 20s"),
            _ => ("Istirahat mata", "Mata 20s"),
        };
        self.show_speech(
            CompanionMood::EyeRest,
            text.to_string(),
            micro.to_string(),
            Some("20s".to_string()),
            Some(NotchPage::Worship),
            9,
            EyeExpression::Hydrate,
        );
    }

    pub fn trigger_pomodoro_done(&mut self, lang: Language) {
        let (text, micro) = match lang {
            Language::En => ("Focus done · 5m break", "Break 5m"),
            _ => ("Fokus beres! Rehat", "Rehat 5m"),
        };
        self.show_speech(
            CompanionMood::Pomodoro,
            text.to_string(),
            micro.to_string(),
            Some("5m".to_string()),
            Some(NotchPage::Focus),
            9,
            EyeExpression::Happy,
        );
    }

    pub fn trigger_battery_low(&mut self, pct: u8, lang: Language) {
        let (text, micro) = match lang {
            Language::En => (format!("Battery {pct}% · plug in"), format!("Bat {pct}%")),
            _ => (format!("Baterai {pct}% · cas yuk"), format!("Cas {pct}%")),
        };
        self.show_speech(
            CompanionMood::BatteryLow,
            text,
            micro,
            Some(format!("{pct}%")),
            Some(NotchPage::System),
            8,
            EyeExpression::Normal,
        );
    }

    /// Menampilkan notifikasi Toast Windows nyata secara adaptif di kapsul Notch (melebar saat pesan panjang,
    /// membawa warna merek aplikasi untuk efek bloom tepi, dan 0 suara ganda).
    pub fn trigger_windows_notif(&mut self, app_name: &str, title: &str, body: &str) {
        self.trigger_windows_notif_with_brand(app_name, app_name, title, body);
    }

    pub fn trigger_windows_notif_with_brand(
        &mut self,
        app_name: &str,
        app_id: &str,
        title: &str,
        body: &str,
    ) {
        let app_resolved = resolve_display_app_label(app_name, app_id, title, body);
        let app_clean = app_resolved.as_str();
        let title_clean = title.trim();
        let body_clean = body.trim();

        let short_app = if app_clean.eq_ignore_ascii_case("WhatsApp") {
            "WA"
        } else if app_clean.eq_ignore_ascii_case("Windows Security") {
            "Win"
        } else if app_clean.eq_ignore_ascii_case("Free Download Manager") {
            "FDM"
        } else {
            app_clean
        };

        let raw_text = if !title_clean.is_empty() && !body_clean.is_empty() && !title_clean.eq_ignore_ascii_case(app_clean) {
            format!("{title_clean}: {body_clean}")
        } else if !title_clean.is_empty() {
            title_clean.to_string()
        } else if !body_clean.is_empty() {
            body_clean.to_string()
        } else {
            format!("Notifikasi {app_clean}")
        };

        // Izinkan pesan panjang hingga 72 karakter agar kapsul melebar mulus mengikuti panjang isi pesan!
        let text = truncate_chars(&raw_text, 72);
        let micro_src = if !title_clean.is_empty() && !body_clean.is_empty() && !title_clean.eq_ignore_ascii_case(app_clean) {
            format!("{short_app} · {title_clean}: {body_clean}")
        } else if !title_clean.is_empty() && !title_clean.eq_ignore_ascii_case(app_clean) {
            format!("{short_app} · {title_clean}")
        } else {
            short_app.to_string()
        };
        let micro = truncate_chars(&micro_src, 34);
        let badge = Some(truncate_chars(short_app, 10));
        let duration = if text.chars().count() > 36 { 9 } else { 7 };
        let brand_hex = app_brand_color_for_context(app_clean, app_id, title_clean, body_clean);

        self.show_speech(
            CompanionMood::WindowsNotif,
            text,
            micro,
            badge,
            Some(NotchPage::Tools),
            duration,
            EyeExpression::Happy,
        );
        if let Some(sp) = self.speech.as_mut() {
            sp.custom_accent_hex = Some(brand_hex);
        }
    }

    /// Reaksi mata ramah saat kursor mendekati kapsul idle.
    pub fn on_hover_peek(&mut self, idle_anim_enabled: bool) -> bool {
        if !idle_anim_enabled || self.speech.is_some() || self.activity == ActivityContext::Meeting {
            return false;
        }
        if self.drowsy_level >= 0.45 {
            return self.wake_from_drowsy();
        }
        if self.expression != EyeExpression::Happy {
            self.expression = EyeExpression::Happy;
            self.look_remaining_secs = 2;
            self.happy_bounce_ms = 340;
            self.start_blink(false);
            return true;
        }
        false
    }

    /// Reaksi organik instan saat pengguna memutar roda mouse (scroll up/down) di aplikasi apa pun.
    pub fn on_scroll_wheel(&mut self, delta: i16, idle_anim_enabled: bool) -> bool {
        if !idle_anim_enabled || delta == 0 || self.activity == ActivityContext::Meeting {
            return false;
        }
        self.scroll_events_this_sec = self.scroll_events_this_sec.saturating_add(1);
        self.secs_since_scroll = 0;
        self.secs_since_idle_chat = 0;

        // Scroll ke bawah (delta < 0) mendorong mata meluncur halus ke bawah; scroll ke atas -> ke atas
        self.scroll_kick_y = if delta < 0 { 1.75 } else { -1.55 };

        if self.drowsy_level >= 0.45 {
            self.wake_from_drowsy();
            return true;
        }
        if self.speech.is_none() && self.wake_surprise_ms == 0 {
            self.expression = EyeExpression::ScrollWatch;
            self.look_remaining_secs = 2;
        }
        true
    }

    /// Memperbarui target pandangan mata (eye-tracking lembut) berdasarkan posisi kursor relatif terhadap kapsul (`-1.0..=1.0`).
    pub fn update_cursor_gaze(&mut self, dx_norm: f32, dy_norm: f32) {
        self.target_gaze_x = dx_norm.clamp(-1.0, 1.0) * 2.1;
        self.target_gaze_y = dy_norm.clamp(-1.0, 1.0) * 1.2;
    }

    fn wake_from_drowsy(&mut self) -> bool {
        self.drowsy_level = 0.0;
        self.wake_surprise_ms = 320;
        self.happy_bounce_ms = 420;
        self.expression = EyeExpression::Surprised;
        self.look_remaining_secs = 2;
        self.blink_openness = 1.0;
        self.blink_anim_ms = 0;
        true
    }

    /// Animasi organik ringan (~18 fps saat idle) untuk napas mikro kapsul, smooth eye-tracking, & partikel tidur `z`.
    pub fn tick_living_ambient(&mut self, dt_ms: u32, reduced_motion: bool) {
        if reduced_motion {
            self.gaze_x = 0.0;
            self.gaze_y = 0.0;
            self.scroll_kick_y = 0.0;
            self.happy_bounce_ms = 0;
            return;
        }
        let dt_s = (dt_ms as f32) / 1000.0;
        self.breath_phase = (self.breath_phase + dt_s * (TAU / 4.4)) % TAU;
        if self.drowsy_level >= 0.45 {
            self.sleep_z_phase = (self.sleep_z_phase + dt_s / 2.2) % 1.0;
        }
        let (tx, ty) = if self.drowsy_level >= 0.45 || self.activity == ActivityContext::Meeting {
            (0.0, 0.4)
        } else {
            (self.target_gaze_x, self.target_gaze_y)
        };
        let lerp = (1.0 - (-dt_s * 7.5).exp()).clamp(0.06, 0.48);
        self.gaze_x += (tx - self.gaze_x) * lerp;
        self.gaze_y += (ty - self.gaze_y) * lerp;
        if (tx - self.gaze_x).abs() <= 0.025 {
            self.gaze_x = tx;
        }
        if (ty - self.gaze_y).abs() <= 0.025 {
            self.gaze_y = ty;
        }
    }

    /// Mengembalikan `true` hanya ketika ada gerak visual aktif di kapsul idle (mata mengejar kursor,
    /// sedang berkedip, loncatan ceria, efek scroll, partikel tidur `z`, atau notifikasi aktif).
    /// Ketika kursor berhenti & mata tenang, mengembalikan `false` agar UI berhenti merender GPU 18 FPS (~0% CPU/GPU).
    pub fn needs_active_idle_render(&self) -> bool {
        if self.blink_anim_ms > 0
            || self.happy_bounce_ms > 0
            || self.wake_surprise_ms > 0
            || self.scroll_kick_y.abs() > 0.03
            || self.drowsy_level >= 0.45
            || self.speech.is_some()
        {
            return true;
        }
        let (tx, ty) = if self.activity == ActivityContext::Meeting {
            (0.0, 0.4)
        } else {
            (self.target_gaze_x, self.target_gaze_y)
        };
        (tx - self.gaze_x).abs() > 0.025 || (ty - self.gaze_y).abs() > 0.025
    }

    /// Menutup notifikasi aktif (mis. saat pengguna mengklik kapsul); mengembalikan halaman tujuan bila ada.
    pub fn dismiss_speech(&mut self) -> Option<NotchPage> {
        let page = self.speech.take().and_then(|s| s.target_page);
        self.speech_spring.set_target(0.0);
        self.expression = EyeExpression::Normal;
        page
    }

    fn start_blink(&mut self, double: bool) {
        self.blink_anim_ms = 1;
        self.double_blink = double;
    }

    fn detect_activity(&mut self, ctx: &CompanionTickCtx<'_>) -> ActivityContext {
        let scrolled_this_sec = self.scroll_events_this_sec > 0;
        if scrolled_this_sec {
            self.scroll_events_this_sec = 0;
            self.secs_since_scroll = 0;
            self.scroll_streak_secs = self.scroll_streak_secs.saturating_add(1);
            self.typing_streak_secs = 0;
            self.secs_since_idle_chat = 0;
        } else {
            self.secs_since_scroll = self.secs_since_scroll.saturating_add(1);
            if self.secs_since_scroll >= 5 {
                self.scroll_streak_secs = 0;
            }
            if ctx.input_active_this_sec {
                self.typing_streak_secs = self.typing_streak_secs.saturating_add(1);
                self.secs_since_idle_chat = 0;
            } else if ctx.user_idle_secs >= 8 {
                self.typing_streak_secs = 0;
            }
        }

        if ctx.cam_active || ctx.mic_active {
            ActivityContext::Meeting
        } else if ctx.music_playing {
            ActivityContext::Music
        } else if self.secs_since_scroll <= 2 && self.scroll_streak_secs >= 2 {
            ActivityContext::Scrolling
        } else if ctx.user_idle_secs >= 45 {
            ActivityContext::IdleAway
        } else if ctx.user_idle_secs < 5 && self.typing_streak_secs >= 3 {
            ActivityContext::Typing
        } else {
            ActivityContext::Active
        }
    }

    /// Evaluasi event 1-detik sadar 5 kondisi lapangan & menghormati 5 filter notif pengguna.
    pub fn tick_second(&mut self, ctx: CompanionTickCtx<'_>) -> bool {
        let mut wake = false;
        let prev_act = self.activity;
        self.activity = self.detect_activity(&ctx);
        let in_meeting = self.activity == ActivityContext::Meeting;
        let hour = ctx.time.hour();

        if self.activity != prev_act
            && self.speech.is_none()
            && self.wake_surprise_ms == 0
            && ctx.idle_anim_enabled
        {
            self.expression = default_expression_for(self.activity, hour);
            wake = true;
        }

        // Progresi mengantuk organik saat diam lama (>= 75 detik) & bangun kaget saat ada input kembali
        if self.activity == ActivityContext::IdleAway
            && ctx.user_idle_secs >= 75
            && ctx.idle_anim_enabled
            && !ctx.expanded
            && !ctx.dragging_or_holding
        {
            self.drowsy_level = (self.drowsy_level + 0.14).min(1.0);
            if self.drowsy_level >= 0.45 && self.speech.is_none() {
                self.expression = EyeExpression::Sleepy;
            }
        } else if ctx.input_active_this_sec
            && self.drowsy_level >= 0.45
            && ctx.idle_anim_enabled
            && !in_meeting
            && self.speech.is_none()
        {
            self.wake_from_drowsy();
            wake = true;
        } else if self.activity != ActivityContext::IdleAway {
            self.drowsy_level = (self.drowsy_level - 0.35).max(0.0);
        }

        // 1. Reset bitmask salat harian saat berganti hari
        let date_key = ctx.date.format("%Y-%m-%d").to_string();
        if self.last_prayer_date != date_key {
            self.last_prayer_date = date_key;
            self.reminded_approaching_mask = 0;
            self.reminded_now_mask = 0;
            self.reminded_water_hour = None;
        }

        // 2. Hitung mundur notifikasi yang sedang tayang
        if let Some(sp) = &mut self.speech {
            if sp.remaining_secs > 1 {
                sp.remaining_secs -= 1;
            } else {
                self.speech = None;
                self.speech_spring.set_target(0.0);
                self.expression = default_expression_for(self.activity, hour);
                wake = true;
            }
        }

        // 3. Pengingat Waktu Salat (prioritas tertinggi; saat Meeting tetap tampil tenang TANPA bunyi)
        if ctx.prayer_reminder_enabled && !ctx.dragging_or_holding {
            let now_min = (ctx.time.hour() * 60 + ctx.time.minute()) as u16;
            for (idx, (name, target)) in ctx.schedule.entries().into_iter().enumerate() {
                let bit = 1u8 << idx;
                if now_min >= target
                    && now_min <= target.saturating_add(1)
                    && (self.reminded_now_mask & bit) == 0
                {
                    self.reminded_now_mask |= bit;
                    self.reminded_approaching_mask |= bit;
                    self.trigger_prayer_reminder(
                        name,
                        target,
                        None,
                        ctx.language,
                        ctx.quiet_mode || in_meeting,
                    );
                    return true;
                }
                if target > now_min {
                    let diff = target - now_min;
                    if (8..=10).contains(&diff) && (self.reminded_approaching_mask & bit) == 0 {
                        self.reminded_approaching_mask |= bit;
                        if self.speech.is_none() && !ctx.expanded {
                            self.trigger_prayer_reminder(
                                name,
                                target,
                                Some(diff),
                                ctx.language,
                                ctx.quiet_mode || in_meeting,
                            );
                            return true;
                        }
                    }
                }
            }
        }

        // 4. Kondisi Musik: bisikan singkat saat lagu baru mulai diputar (bila filter musik ON & bukan Meeting)
        if ctx.music_playing {
            let title = ctx.music_title.trim();
            if !title.is_empty()
                && !title.eq_ignore_ascii_case("tidak ada media aktif")
                && self.last_announced_track != title
            {
                self.last_announced_track = title.to_string();
                if ctx.notif_music_enabled
                    && !in_meeting
                    && !ctx.expanded
                    && !ctx.dragging_or_holding
                    && self.speech.is_none()
                {
                    self.trigger_music_whisper(title);
                    return true;
                }
            }
        } else if !self.last_announced_track.is_empty() {
            self.last_announced_track.clear();
        }

        // 5. Kondisi Fokus & Mengetik (Pomodoro / 20-20-20 / mengetik intens 15m)
        if ctx.notif_typing_care_enabled && !ctx.dragging_or_holding {
            if ctx.pomodoro_focus_just_completed {
                self.trigger_pomodoro_done(ctx.language);
                if !ctx.quiet_mode && !in_meeting {
                    self.pending_chime = Some(CompanionChime::SoftReminder);
                }
                return true;
            }
            if ctx.eye20_just_triggered && !ctx.expanded && !in_meeting && self.speech.is_none() {
                self.trigger_eye_rest_reminder(ctx.language);
                return true;
            }
            if self.activity == ActivityContext::Typing
                && self.typing_streak_secs >= TYPING_CARE_INTERVAL_SECS
                && !ctx.expanded
                && self.speech.is_none()
            {
                self.typing_streak_secs = 0;
                self.trigger_typing_care(ctx.language);
                return true;
            }
        }

        // 5b. Kondisi Scroll terus-menerus (doomscrolling >= 90 dtk) -> bisikan singkat ramah
        if self.activity == ActivityContext::Scrolling
            && self.scroll_streak_secs >= SCROLL_CARE_INTERVAL_SECS
            && (ctx.notif_greeting_enabled || ctx.notif_typing_care_enabled)
            && !in_meeting
            && !ctx.expanded
            && !ctx.dragging_or_holding
            && self.speech.is_none()
        {
            self.scroll_streak_secs = 0;
            self.trigger_scroll_care(ctx.language);
            return true;
        }

        // 6. Kondisi Hidrasi & Baterai Lemah (ditahan saat Meeting agar tidak mengganggu)
        if ctx.notif_wellness_battery_enabled && !in_meeting {
            if ctx.battery_charging || ctx.battery_pct > 25 {
                self.reminded_low_battery = false;
            } else if ctx.battery_pct <= 20
                && !ctx.battery_charging
                && !self.reminded_low_battery
                && !ctx.expanded
                && !ctx.dragging_or_holding
                && self.speech.is_none()
            {
                self.reminded_low_battery = true;
                self.trigger_battery_low(ctx.battery_pct, ctx.language);
                return true;
            }
            if (9..=21).contains(&hour)
                && ctx.time.minute() == 0
                && ctx.water_pct < 100
                && self.reminded_water_hour != Some(hour)
                && !ctx.expanded
                && !ctx.dragging_or_holding
                && !ctx.music_playing
                && self.speech.is_none()
            {
                self.reminded_water_hour = Some(hour);
                self.trigger_water_reminder(ctx.language);
                return true;
            }
        }

        // 7. Mikro-animasi mata & sapaan "Hi!" saat idle tenang (ditahan saat Meeting / Dragging / Expanded)
        if !ctx.idle_anim_enabled || ctx.expanded || ctx.dragging_or_holding {
            return wake;
        }

        if self.look_remaining_secs > 0 {
            self.look_remaining_secs -= 1;
            if self.look_remaining_secs == 0 && self.speech.is_none() && self.wake_surprise_ms == 0 {
                self.expression = if self.drowsy_level >= 0.45 {
                    EyeExpression::Sleepy
                } else {
                    default_expression_for(self.activity, hour)
                };
                wake = true;
            }
        }

        if !ctx.music_playing
            && self.expression != EyeExpression::Happy
            && self.wake_surprise_ms == 0
        {
            if self.secs_until_blink > 1 {
                self.secs_until_blink -= 1;
            } else {
                const INTERVALS: [u16; 6] = [4, 6, 5, 7, 4, 5];
                self.blink_count = self.blink_count.wrapping_add(1);
                let is_double = self.blink_count.is_multiple_of(4);
                self.start_blink(is_double);
                self.secs_until_blink = INTERVALS[(self.blink_count as usize) % INTERVALS.len()];
                if self.speech.is_none()
                    && self.look_remaining_secs == 0
                    && self.drowsy_level < 0.45
                    && matches!(
                        self.activity,
                        ActivityContext::IdleAway | ActivityContext::Active
                    )
                {
                    if self.blink_count.is_multiple_of(6) {
                        self.expression = EyeExpression::Wink;
                        self.look_remaining_secs = 2;
                        self.happy_bounce_ms = 340;
                    } else if self.blink_count.is_multiple_of(5) {
                        self.expression = EyeExpression::LookLeft;
                        self.look_remaining_secs = 2;
                    } else if self.blink_count.is_multiple_of(7) {
                        self.expression = EyeExpression::LookRight;
                        self.look_remaining_secs = 2;
                    }
                }
                wake = true;
            }
        }

        // Sapaan "Hi!" HANYA saat benar-benar idle (`IdleAway` atau `Active` santai, bukan `Typing`/`Meeting`/`Music`)
        if self.speech.is_none()
            && ctx.notif_greeting_enabled
            && matches!(self.activity, ActivityContext::IdleAway | ActivityContext::Active)
        {
            self.secs_since_idle_chat = self.secs_since_idle_chat.saturating_add(1);
            if self.secs_since_idle_chat >= IDLE_CHAT_INTERVAL_SECS {
                self.trigger_idle_chat(ctx.language);
                wake = true;
            }
        }

        wake
    }

    /// Maju satu frame animasi 60 fps (hanya dipanggil saat animasi bangun; mengembalikan `false` saat diam -> 0% CPU).
    pub fn tick_frame(&mut self, dt_ms: u32, reduced_motion: bool) -> bool {
        let mut moving = false;

        let sp_moving = self.speech_spring.step(
            (dt_ms as f32) / 1000.0,
            SpringConfig::NORMAL,
            reduced_motion,
        );
        if sp_moving {
            moving = true;
        }
        if self.speech.is_some() && self.speech_reveal < 1.0 {
            if reduced_motion {
                self.speech_reveal = 1.0;
            } else {
                self.speech_reveal = (self.speech_reveal + (dt_ms as f32) / 280.0).min(1.0);
                if self.speech_reveal < 1.0 {
                    moving = true;
                }
            }
        }

        if self.blink_anim_ms > 0 {
            if reduced_motion {
                self.blink_anim_ms = 0;
                self.blink_openness = 1.0;
            } else {
                let total = if self.double_blink {
                    BLINK_DOUBLE_MS
                } else {
                    BLINK_SINGLE_MS
                };
                self.blink_anim_ms = self.blink_anim_ms.saturating_add(dt_ms);
                if self.blink_anim_ms >= total {
                    self.blink_anim_ms = 0;
                    self.blink_openness = 1.0;
                } else {
                    let t = self.blink_anim_ms as f32;
                    let close_amt = if !self.double_blink {
                        (PI * (t / BLINK_SINGLE_MS as f32)).sin()
                    } else if t < 190.0 {
                        (PI * (t / 190.0)).sin()
                    } else if t < 260.0 {
                        0.0
                    } else {
                        (PI * ((t - 260.0) / 200.0)).sin()
                    };
                    self.blink_openness = (1.0 - 0.88 * close_amt.clamp(0.0, 1.0)).clamp(0.12, 1.0);
                    moving = true;
                }
            }
        }

        if self.wake_surprise_ms > 0 {
            if reduced_motion || self.wake_surprise_ms <= dt_ms {
                self.wake_surprise_ms = 0;
                if self.expression == EyeExpression::Surprised && self.speech.is_none() {
                    self.expression = EyeExpression::Happy;
                    self.look_remaining_secs = 2;
                }
            } else {
                self.wake_surprise_ms -= dt_ms;
                moving = true;
            }
        }

        if self.happy_bounce_ms > 0 {
            if reduced_motion || self.happy_bounce_ms <= dt_ms {
                self.happy_bounce_ms = 0;
            } else {
                self.happy_bounce_ms -= dt_ms;
                moving = true;
            }
        }

        if self.scroll_kick_y.abs() > 0.03 {
            if reduced_motion {
                self.scroll_kick_y = 0.0;
            } else {
                let dt_s = (dt_ms as f32) / 1000.0;
                self.scroll_kick_y *= (-dt_s * 11.0).exp();
                if self.scroll_kick_y.abs() <= 0.03 {
                    self.scroll_kick_y = 0.0;
                } else {
                    moving = true;
                }
            }
        }

        moving
    }
}

fn default_expression_for(activity: ActivityContext, hour: u32) -> EyeExpression {
    match activity {
        ActivityContext::Typing => EyeExpression::FocusDown,
        ActivityContext::Scrolling => EyeExpression::ScrollWatch,
        ActivityContext::Music => EyeExpression::MusicGroove,
        ActivityContext::IdleAway if !(4..23).contains(&hour) => EyeExpression::Sleepy,
        _ => {
            if !(4..23).contains(&hour) {
                EyeExpression::Sleepy
            } else {
                EyeExpression::Normal
            }
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prayer::{calculate_kemenag, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS};

    fn sample_schedule(date: NaiveDate) -> PrayerSchedule {
        calculate_kemenag(date, DEFAULT_LAT_DEG, DEFAULT_LON_DEG, DEFAULT_TZ_HOURS)
    }

    fn base_ctx<'a>(date: NaiveDate, time: NaiveTime, sched: PrayerSchedule) -> CompanionTickCtx<'a> {
        CompanionTickCtx {
            date,
            time,
            schedule: sched,
            language: Language::Id,
            expanded: false,
            dragging_or_holding: false,
            music_playing: false,
            music_title: "",
            cam_active: false,
            mic_active: false,
            user_idle_secs: 10,
            input_active_this_sec: false,
            quiet_mode: false,
            idle_anim_enabled: true,
            prayer_reminder_enabled: true,
            notif_greeting_enabled: true,
            notif_typing_care_enabled: true,
            notif_music_enabled: true,
            notif_wellness_battery_enabled: true,
            battery_pct: 85,
            battery_charging: false,
            water_pct: 60,
            eye20_just_triggered: false,
            pomodoro_focus_just_completed: false,
        }
    }

    #[test]
    fn startup_greeting_is_concise_and_happy() {
        let morning = NaiveTime::from_hms_opt(8, 30, 0).unwrap();
        let st = CompanionState::new(true, morning, Language::Id);
        let speech = st.speech.as_ref().expect("Startup greeting harus aktif");
        assert_eq!(speech.mood, CompanionMood::Greeting);
        assert!(speech.text.chars().count() <= 24, "Teks harus minimalis ringkas: {}", speech.text);
        assert!(speech.micro_text.chars().count() <= 14);
        assert_eq!(st.expression, EyeExpression::Happy);
    }

    #[test]
    fn idle_eyes_blink_smoothly_and_stop_animation_after_blink_finishes() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let time = NaiveTime::from_hms_opt(10, 15, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);

        let mut started_blink = false;
        for _ in 0..8 {
            if st.tick_second(base_ctx(date, time, sched)) && st.blink_anim_ms > 0 {
                started_blink = true;
                break;
            }
        }
        assert!(started_blink);

        let mut min_open = 1.0_f32;
        let mut still_moving = true;
        for _ in 0..60 {
            still_moving = st.tick_frame(16, false);
            min_open = min_open.min(st.blink_openness);
            if !still_moving {
                break;
            }
        }
        assert!(min_open < 0.25);
        assert!(!still_moving);
        assert!((st.blink_openness - 1.0).abs() < 0.01);
    }

    #[test]
    fn prayer_time_triggers_concise_reminder_and_respects_filter_toggle() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let dzuhur_time = NaiveTime::from_hms_opt(
            u32::from(sched.dzuhur_min / 60),
            u32::from(sched.dzuhur_min % 60),
            0,
        )
        .unwrap();

        // Jika filter salat dimatikan -> tidak boleh muncul
        let mut off_st = CompanionState::new(false, dzuhur_time, Language::Id);
        let mut off_ctx = base_ctx(date, dzuhur_time, sched);
        off_ctx.prayer_reminder_enabled = false;
        off_st.tick_second(off_ctx);
        assert!(off_st.speech.is_none());

        // Jika filter salat aktif -> muncul ringkas + nada adzan
        let mut st = CompanionState::new(false, dzuhur_time, Language::Id);
        assert!(st.tick_second(base_ctx(date, dzuhur_time, sched)));
        let speech = st.speech.as_ref().unwrap();
        assert_eq!(speech.mood, CompanionMood::PrayerNow);
        assert!(speech.text.contains("Dzuhur") && speech.text.chars().count() <= 22);
        assert_eq!(st.take_pending_chime(), Some(CompanionChime::Adzan));
    }

    #[test]
    fn meeting_context_silences_idle_chatter_and_mutes_prayer_chime() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);
        st.secs_since_idle_chat = IDLE_CHAT_INTERVAL_SECS;

        let mut ctx = base_ctx(date, time, sched);
        ctx.mic_active = true;
        st.tick_second(ctx);
        assert_eq!(st.activity, ActivityContext::Meeting);
        assert!(
            st.speech.is_none(),
            "Saat rapat/meeting, sapaan idle & minum air harus ditahan otomatis"
        );

        // Waktu salat saat meeting tetap tampil tenang TANPA bunyi adzan
        let maghrib_time = NaiveTime::from_hms_opt(
            u32::from(sched.maghrib_min / 60),
            u32::from(sched.maghrib_min % 60),
            0,
        )
        .unwrap();
        let mut mctx = base_ctx(date, maghrib_time, sched);
        mctx.cam_active = true;
        assert!(st.tick_second(mctx));
        assert_eq!(st.speech.as_ref().map(|s| s.mood), Some(CompanionMood::PrayerNow));
        assert_eq!(st.take_pending_chime(), None, "Tidak boleh membunyikan adzan saat mic/cam meeting aktif");
    }

    #[test]
    fn typing_and_music_contexts_trigger_contextual_minimal_whispers() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let time = NaiveTime::from_hms_opt(10, 15, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);

        // 1. Kondisi Mengetik intens -> mata FocusDown, tidak diganggu "Hi!" acak
        st.secs_since_idle_chat = IDLE_CHAT_INTERVAL_SECS;
        for _ in 0..4 {
            let mut ctx = base_ctx(date, time, sched);
            ctx.user_idle_secs = 0;
            ctx.input_active_this_sec = true;
            st.tick_second(ctx);
        }
        assert_eq!(st.activity, ActivityContext::Typing);
        assert_eq!(st.expression, EyeExpression::FocusDown);
        assert!(st.speech.is_none(), "Tidak boleh mengganggu dengan 'Hi!' saat pengguna aktif mengetik");

        // 2. Kondisi Musik -> ganti lagu memicu bisikan judul singkat
        let mut mctx = base_ctx(date, time, sched);
        mctx.music_playing = true;
        mctx.music_title = "Langit di Balik Jendela";
        assert!(st.tick_second(mctx));
        assert_eq!(st.activity, ActivityContext::Music);
        assert_eq!(st.speech.as_ref().map(|s| s.mood), Some(CompanionMood::MusicNow));
        assert!(st.speech.as_ref().unwrap().text.chars().count() <= 19);
    }

    #[test]
    fn idle_away_respects_greeting_filter_and_drag_aside_guard() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let time = NaiveTime::from_hms_opt(10, 15, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);
        st.secs_since_idle_chat = IDLE_CHAT_INTERVAL_SECS;

        let mut ctx = base_ctx(date, time, sched);
        ctx.user_idle_secs = 60;
        ctx.notif_greeting_enabled = false;
        st.tick_second(ctx);
        assert_eq!(st.activity, ActivityContext::IdleAway);
        assert!(st.speech.is_none(), "Filter notif_greeting_enabled=false harus menahan sapaan Hi!");

        ctx.notif_greeting_enabled = true;
        ctx.dragging_or_holding = true;
        st.tick_second(ctx);
        assert!(st.speech.is_none(), "Drag-Aside harus tetap menahan sapaan idle");

        ctx.dragging_or_holding = false;
        assert!(st.tick_second(ctx));
        assert_eq!(st.speech.as_ref().map(|s| s.mood), Some(CompanionMood::Greeting));
    }

    #[test]
    fn scroll_wheel_drives_scroll_watch_gaze_kick_and_doomscroll_whisper() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let time = NaiveTime::from_hms_opt(10, 15, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);

        // Scroll ke bawah -> mata langsung meluncur sedikit ke bawah
        assert!(st.on_scroll_wheel(-120, true));
        assert!(st.scroll_kick_y > 0.8, "Scroll down harus mendorong mata ke bawah");

        // Scroll ke atas -> mata meluncur ke atas
        assert!(st.on_scroll_wheel(120, true));
        assert!(st.scroll_kick_y < -0.8, "Scroll up harus mendorong mata ke atas");

        // Scroll beruntun selama 3 detik -> masuk kondisi Scrolling + ekspresi ScrollWatch
        for _ in 0..3 {
            st.on_scroll_wheel(-120, true);
            let mut ctx = base_ctx(date, time, sched);
            ctx.user_idle_secs = 0;
            ctx.input_active_this_sec = true;
            st.tick_second(ctx);
        }
        assert_eq!(st.activity, ActivityContext::Scrolling);
        assert_eq!(st.expression, EyeExpression::ScrollWatch);

        // Doomscrolling >= 90 detik -> muncul bisikan singkat ScrollCare
        st.scroll_streak_secs = 89;
        st.on_scroll_wheel(-120, true);
        let mut ctx = base_ctx(date, time, sched);
        ctx.user_idle_secs = 0;
        ctx.input_active_this_sec = true;
        assert!(st.tick_second(ctx));
        assert_eq!(st.speech.as_ref().map(|s| s.mood), Some(CompanionMood::ScrollCare));
        assert!(st.speech.as_ref().unwrap().text.chars().count() <= 22);
    }

    #[test]
    fn long_idle_becomes_drowsy_and_wakes_up_surprised_then_happy() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let sched = sample_schedule(date);
        let time = NaiveTime::from_hms_opt(14, 15, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);

        // Idle lama >= 90 detik -> mengantuk (Sleepy + drowsy_level naik)
        for _ in 0..6 {
            let mut ctx = base_ctx(date, time, sched);
            ctx.user_idle_secs = 95;
            ctx.notif_greeting_enabled = false;
            st.tick_second(ctx);
        }
        assert_eq!(st.activity, ActivityContext::IdleAway);
        assert!(st.drowsy_level >= 0.5, "Idle lama harus membuat companion mengantuk");
        assert_eq!(st.expression, EyeExpression::Sleepy);

        // Begitu user menggerakkan/scroll -> langsung kaget bangun (Surprised) lalu Happy
        st.on_scroll_wheel(-120, true);
        assert_eq!(st.expression, EyeExpression::Surprised);
        assert!(st.drowsy_level < 0.1);

        for _ in 0..25 {
            st.tick_frame(20, false);
        }
        assert_eq!(
            st.expression,
            EyeExpression::Happy,
            "Setelah kaget bangun ~320 ms, mata harus langsung tersenyum ceria"
        );
    }

    #[test]
    fn cursor_gaze_tracks_smoothly_within_safe_bounds_and_breathing_advances() {
        let time = NaiveTime::from_hms_opt(10, 15, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);

        st.update_cursor_gaze(5.0, -5.0);
        let phase_before = st.breath_phase;
        for _ in 0..20 {
            st.tick_living_ambient(55, false);
        }
        assert!(st.breath_phase != phase_before, "Fase napas hidup harus maju");
        assert!(st.gaze_x > 0.5 && st.gaze_x <= 2.2, "gaze_x ter-clamp lembut: {}", st.gaze_x);
        assert!(st.gaze_y < -0.3 && st.gaze_y >= -1.3, "gaze_y ter-clamp lembut: {}", st.gaze_y);
    }

    #[test]
    fn whatsapp_via_browser_or_host_uses_whatsapp_green_instead_of_blue() {
        let time = NaiveTime::from_hms_opt(19, 10, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);

        // Kasus 1: WhatsApp Web melalui Chrome (attribution web.whatsapp.com di body)
        st.trigger_windows_notif_with_brand(
            "Chrome",
            "Chrome",
            "Rina",
            "Presentasi siap dicek · web.whatsapp.com",
        );
        let sp1 = st.speech.as_ref().expect("speech aktif");
        assert_eq!(
            sp1.custom_accent_hex,
            Some(0x25D366),
            "WhatsApp Web dari Chrome wajib hijau WhatsApp #25D366, bukan biru Chrome"
        );
        assert_eq!(sp1.badge.as_deref(), Some("WA"));

        // Kasus 2: Toast berlabel WhatsApp lewat host Windows (Explorer / PowerShell)
        st.trigger_windows_notif_with_brand(
            "PowerShell",
            "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe",
            "WhatsApp · Rina",
            "File desain revisi final sudah beres!",
        );
        let sp2 = st.speech.as_ref().expect("speech aktif");
        assert_eq!(
            sp2.custom_accent_hex,
            Some(0x25D366),
            "Notif WhatsApp melalui host Windows wajib hijau WhatsApp #25D366, bukan biru"
        );
        assert_eq!(sp2.badge.as_deref(), Some("WA"));

        // Kasus 3: Notif Chrome biasa tanpa nama web-app tetap biru Chrome #4285F4
        st.trigger_windows_notif_with_brand("Chrome", "Chrome", "Unduhan Selesai", "laporan.pdf");
        let sp3 = st.speech.as_ref().expect("speech aktif");
        assert_eq!(sp3.custom_accent_hex, Some(0x4285F4));
    }

    #[test]
    fn idle_render_goes_dormant_when_cursor_stops_and_wakes_on_motion() {
        let time = NaiveTime::from_hms_opt(11, 0, 0).unwrap();
        let mut st = CompanionState::new(false, time, Language::Id);
        // Awalnya diam tanpa target gerak -> hemat CPU/GPU (false)
        assert!(!st.needs_active_idle_render());

        // Saat kursor berpindah -> wajib aktif mengejar kursor (true)
        st.update_cursor_gaze(0.85, 0.45);
        assert!(st.needs_active_idle_render());

        // Setelah beberapa tick (~1.2 dtk), mata tiba di target & kembali tidur hemat daya (false)
        for _ in 0..24 {
            st.tick_living_ambient(55, false);
        }
        assert!(
            !st.needs_active_idle_render(),
            "Setelah gaze mencapai target, idle render harus berhenti agar GPU 0%"
        );
    }
}
