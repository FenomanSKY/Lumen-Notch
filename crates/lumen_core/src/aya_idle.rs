// [Diubah oleh Gemini - 2026-12-12] Mesin animasi idle clean-room terinspirasi hasil bedah Aya Notch:
// (1) Spring analitik 4-kurva asimetris, (2) Startup cursive "hello" 372 DIP, (3) Ambient Center-Stage IdleEyes + "Hai!" tiap kunjungan ke-3,
// (4) Fisika taktil kapsul (Hover Scale + Press Squish 0.93x + Elastic Bounce + Drop Recoil Partikel), (5) ThinGlance & MinimalPeek berkala,
// serta helper Color Picker Pro (RGB/HSL/CMYK/WCAG) & Lyric Slide cubic ease-out.

use std::f32::consts::PI;

/// Lebar target kapsul saat animasi pembuka cursive `"hello"` berjalan.
pub const INTRO_HELLO_WIDTH_DIP: f32 = 372.0;
pub const INTRO_HELLO_HEIGHT_DIP: f32 = 46.0;
pub const INTRO_HELLO_TOTAL_MS: u32 = 4_800;

/// Kurva spring & easing analitik asimetris (buka underdamped lembut, tutup critically damped tegas).
pub struct AyaCurves;

impl AyaCurves {
    /// Kurva 0 buka (`460 ms`): underdamped spring analitik (overshoot halus maks ~1.03).
    pub fn open_spring(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let exp = (-6.4 * t).exp();
        let val = 1.0 - exp * ((4.8 * t).cos() + (4.0 / 3.0) * (4.8 * t).sin()) - 0.00206 * t * t * t;
        val.clamp(0.0, 1.035)
    }

    /// Kurva 0 tutup (`300 ms`): critically damped spring (0 pantulan, cepat dan tegas).
    pub fn close_spring(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let val = 1.0 - (-9.0 * t).exp() * (1.0 + 9.0 * t) + 0.001234 * t * t * t;
        val.clamp(0.0, 1.0)
    }

    /// Kurva 1 (`260 ms`): ease-out cubic `1 - (1 - t)^3`.
    pub fn ease_out_cubic(t: f32) -> f32 {
        let inv = 1.0 - t.clamp(0.0, 1.0);
        1.0 - inv * inv * inv
    }

    /// Kurva 2 (`460 ms`): ease-out quint `1 - (1 - t)^5`.
    pub fn ease_out_quint(t: f32) -> f32 {
        let inv = 1.0 - t.clamp(0.0, 1.0);
        1.0 - inv * inv * inv * inv * inv
    }

    /// Kurva 3 (`260–300 ms`): pop elastis sinusoidal (overshoot hingga ~1.08 saat melepas klik).
    pub fn elastic_pop(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        1.0 - inv * inv * inv + 0.5 * inv * (PI * inv).sin()
    }

    /// Smoothstep `3t^2 - 2t^3`.
    pub fn smoothstep(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Durasi interupsi dinamis saat animasi berbalik arah di tengah gerak.
    pub fn interrupt_duration_ms(base_ms: f32, remaining_frac: f32, speed_scale: f32) -> f32 {
        let rem = remaining_frac.abs().clamp(0.0, 1.0);
        base_ms * rem.sqrt().max(0.38) * speed_scale.clamp(0.4, 2.0)
    }
}

/// PRNG ringan Xorshift64 deterministik untuk jadwal animasi organik (tanpa crate `rand`).
#[derive(Debug, Clone)]
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Bilangan acak seragam `[0.0, 1.0)`.
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

/// Animasi pembuka cursive `"hello"` saat aplikasi baru menyala (atau diuji lewat Command Palette).
#[derive(Debug, Clone, Default)]
pub struct IntroHelloState {
    pub active: bool,
    pub elapsed_ms: u32,
}

impl IntroHelloState {
    pub fn start(&mut self) {
        self.active = true;
        self.elapsed_ms = 0;
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.elapsed_ms = 0;
    }

    /// Maju `dt_ms`. Mengembalikan `true` selama intro masih aktif.
    pub fn tick(&mut self, dt_ms: u32, reduced_motion: bool) -> bool {
        if !self.active {
            return false;
        }
        if reduced_motion {
            self.cancel();
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        if self.elapsed_ms >= INTRO_HELLO_TOTAL_MS {
            self.cancel();
            return false;
        }
        true
    }

    /// Faktor ekspansi kapsul (`0.0` = kapsul idle normal, `1.0` = kapsul lebar 372 DIP).
    pub fn expand_factor(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t_ms = self.elapsed_ms as f32;
        if t_ms < 460.0 {
            AyaCurves::open_spring(t_ms / 460.0)
        } else if t_ms > (INTRO_HELLO_TOTAL_MS as f32 - 420.0) {
            let rem = ((INTRO_HELLO_TOTAL_MS as f32) - t_ms).max(0.0) / 420.0;
            1.0 - AyaCurves::close_spring(1.0 - rem)
        } else {
            1.0
        }
    }

    /// Progres goresan pena cursive `"hello"` (`0.0..=1.0`).
    pub fn stroke_progress(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t_ms = self.elapsed_ms as f32;
        if t_ms <= 340.0 {
            0.0
        } else {
            let p = ((t_ms - 340.0) / 3_150.0).clamp(0.0, 1.0);
            // Smooth sedikit di awal dan akhir goresan
            p * p * (3.0 - 2.0 * p) * 0.35 + p * 0.65
        }
    }

    /// Opasitas goresan `"hello"` (`0.0..=1.0`).
    pub fn text_opacity(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t_ms = self.elapsed_ms as f32;
        if t_ms < 340.0 {
            0.0
        } else if t_ms < 540.0 {
            AyaCurves::smoothstep((t_ms - 340.0) / 200.0)
        } else if t_ms > (INTRO_HELLO_TOTAL_MS as f32 - 580.0) {
            let f = ((INTRO_HELLO_TOTAL_MS as f32 - t_ms) / 580.0).clamp(0.0, 1.0);
            AyaCurves::smoothstep(f)
        } else {
            1.0
        }
    }
}

/// Snapshot visual siap-render untuk Ambient Center-Stage `IdleEyes` (khas Aya Notch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenterEyesRender {
    /// Easing masuk/keluar `0.0..=1.0` (mengatur memudarnya jam/baterai = `1.0 - presence`).
    pub presence: f32,
    /// Pergeseran vertikal naik dari bawah kapsul (`+5.0 -> 0.0 DIP`).
    pub y_offset_dip: f32,
    /// Skala tinggi pil mata (`0.2..=1.0` saat masuk, dikalikan `blink_scale`).
    pub height_scale: f32,
    /// Keterbukaan mata akibat kedipan kosinus `280 ms` (`0.12..=1.0`).
    pub blink_openness: f32,
    /// Lirik horizontal halus (`-1.0..=1.0`).
    pub gaze_x: f32,
    /// Apakah sedang menampilkan senyum lengkung `^ ^` + teks `"Hai!"` (setiap kunjungan ke-3 pada `0.9s..2.7s`).
    pub show_smile_hai: bool,
    /// Opasitas transisi halus senyum `"Hai!"` (`0.0..=1.0`).
    pub smile_alpha: f32,
}

/// Mesin Center-Stage `IdleEyes`: muncul berkala setiap `18–50 detik` selama `3.4–4.6 detik`,
/// memudarkan jam/baterai sejenak, mengedip `280 ms`, dan tersenyum `"Hai!"` tiap kunjungan ke-3!
#[derive(Debug, Clone)]
pub struct AmbientCenterEyesState {
    rng: XorShift64,
    pub active: bool,
    pub cooldown_ms: u32,
    pub elapsed_ms: u32,
    pub duration_ms: u32,
    pub blink_at_ms: u32,
    pub visit_count: u32,
    gaze_dir: f32,
    pub current_gaze_x: f32,
}

impl Default for AmbientCenterEyesState {
    fn default() -> Self {
        Self::new(0xA7A1_D1E5_2026_1212)
    }
}

impl AmbientCenterEyesState {
    pub fn new(seed: u64) -> Self {
        let mut rng = XorShift64::new(seed);
        // Kunjungan pertama lebih cepat sedikit (~14-22 detik) agar terasa hidup segera setelah startup
        let first_wait = 14_000 + (rng.next_f32() * 8_000.0) as u32;
        Self {
            rng,
            active: false,
            cooldown_ms: first_wait,
            elapsed_ms: 0,
            duration_ms: 4_000,
            blink_at_ms: 1_800,
            visit_count: 0,
            gaze_dir: 1.0,
            current_gaze_x: 0.0,
        }
    }

    /// Paksa mulai satu kunjungan Center-Stage Eyes (berguna untuk uji & Command Palette).
    pub fn trigger_now(&mut self, force_hai_smile: bool) {
        self.active = true;
        self.elapsed_ms = 0;
        self.duration_ms = 3_400 + (self.rng.next_f32() * 1_200.0) as u32;
        self.blink_at_ms = 1_500 + (self.rng.next_f32() * 700.0) as u32;
        if force_hai_smile {
            let rem = self.visit_count % 3;
            self.visit_count += 3 - rem;
        } else {
            self.visit_count = self.visit_count.saturating_add(1);
        }
        self.gaze_dir = if self.rng.next_f32() >= 0.5 { 1.0 } else { -1.0 };
        self.current_gaze_x = 0.0;
    }

    pub fn cancel(&mut self) {
        if self.active {
            self.active = false;
            self.elapsed_ms = 0;
            self.cooldown_ms = 18_000 + (self.rng.next_f32() * 32_000.0) as u32;
        }
    }

    /// Evaluasi hemat daya 1-detik saat timer 60fps sedang tidur: menghitung mundur `18–50 dtk`
    /// dan mengembalikan `true` tepat saat kunjungan Center-Stage `IdleEyes` dimulai!
    pub fn tick_cooldown_second(&mut self, can_appear: bool, reduced_motion: bool) -> bool {
        if reduced_motion || !can_appear {
            self.cancel();
            return false;
        }
        if self.active {
            return true;
        }
        if self.cooldown_ms <= 1_000 {
            self.trigger_now(false);
            true
        } else {
            self.cooldown_ms -= 1_000;
            false
        }
    }

    /// Maju `dt_ms` saat kapsul idle tenang. `can_appear` harus `false` bila panel terbuka, musik/notif aktif, atau Meeting.
    pub fn tick(
        &mut self,
        dt_ms: u32,
        can_appear: bool,
        cursor_gaze_override: Option<f32>,
        reduced_motion: bool,
    ) -> bool {
        if reduced_motion || !can_appear {
            self.cancel();
            return false;
        }
        if !self.active {
            if self.cooldown_ms <= dt_ms {
                self.trigger_now(false);
                return true;
            }
            self.cooldown_ms -= dt_ms;
            return false;
        }

        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        if self.elapsed_ms >= self.duration_ms {
            self.cancel();
            return false;
        }

        // Lirik natural: 0..0.7s tengah -> 0.7..1.5s sisi acak -> 1.5..2.3s sisi seberang -> 2.3s+ tengah
        let t_s = self.elapsed_ms as f32 / 1000.0;
        let auto_target = if t_s < 0.7 {
            0.0
        } else if t_s < 1.5 {
            0.75 * self.gaze_dir
        } else if t_s < 2.3 {
            -0.75 * self.gaze_dir
        } else {
            0.0
        };
        let target_gaze = cursor_gaze_override.unwrap_or(auto_target).clamp(-1.0, 1.0);
        let alpha = (1.0 - (-(dt_ms as f32 / 1000.0) * 10.0).exp()).clamp(0.10, 0.35);
        self.current_gaze_x += (target_gaze - self.current_gaze_x) * alpha;
        true
    }

    pub fn render_state(&self) -> Option<CenterEyesRender> {
        if !self.active {
            return None;
        }
        const FADE_MS: f32 = 400.0;
        const BLINK_MS: f32 = 280.0;
        let t_ms = self.elapsed_ms as f32;
        let dur_ms = self.duration_ms.max(1_000) as f32;

        let raw_p = if t_ms < FADE_MS {
            t_ms / FADE_MS
        } else if t_ms > dur_ms - FADE_MS {
            ((dur_ms - t_ms) / FADE_MS).max(0.0)
        } else {
            1.0
        };
        let presence = AyaCurves::smoothstep(raw_p);
        if presence <= 0.005 {
            return None;
        }

        let blink_openness = if t_ms >= self.blink_at_ms as f32
            && t_ms <= self.blink_at_ms as f32 + BLINK_MS
        {
            let bt = (t_ms - self.blink_at_ms as f32) / BLINK_MS;
            (PI * bt).cos().abs().max(0.12)
        } else {
            1.0
        };

        // Setiap kunjungan ke-3: senyum ^ ^ + "Hai!" pada rentang 0.9s..2.7s
        let is_third = self.visit_count > 0 && self.visit_count.is_multiple_of(3);
        let t_s = t_ms / 1000.0;
        let smile_alpha = if is_third && (0.9..=2.7).contains(&t_s) {
            if t_s < 1.15 {
                AyaCurves::smoothstep((t_s - 0.9) / 0.25)
            } else if t_s > 2.45 {
                AyaCurves::smoothstep((2.7 - t_s) / 0.25)
            } else {
                1.0
            }
        } else {
            0.0
        };

        Some(CenterEyesRender {
            presence,
            y_offset_dip: (1.0 - presence) * 5.0,
            height_scale: 0.2 + 0.8 * presence,
            blink_openness,
            gaze_x: self.current_gaze_x,
            show_smile_hai: smile_alpha > 0.05,
            smile_alpha,
        })
    }
}

/// Partikel mikro hijau-putih saat file dijatuhkan ke Notch (drop celebration burst).
#[derive(Debug, Clone, Copy)]
pub struct DropBurstParticle {
    pub angle_rad: f32,
    pub speed_dip: f32,
    pub green: bool,
    pub radius: f32,
}

/// Fisika taktil kapsul idle: Hover Scale (`1.022x`), Press Squish (`0.93x`), Elastic Bounce Release (`260 ms`),
/// serta Drop Recoil + partikel selebrasi hijau-putih (`550 ms`).
#[derive(Debug, Clone)]
pub struct TactileCapsuleState {
    hovered: bool,
    pressed: bool,
    hover_t: f32,
    press_t: f32,
    release_bounce_ms: u32,
    drop_burst_ms: u32,
    pub scale: f32,
}

impl Default for TactileCapsuleState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_t: 0.0,
            press_t: 0.0,
            release_bounce_ms: 0,
            drop_burst_ms: 0,
            scale: 1.0,
        }
    }
}

impl TactileCapsuleState {
    pub fn set_hovered(&mut self, hovered: bool) -> bool {
        if self.hovered != hovered {
            self.hovered = hovered;
            true
        } else {
            false
        }
    }

    pub fn set_pressed(&mut self, pressed: bool) -> bool {
        if self.pressed == pressed {
            return false;
        }
        let was_pressed = self.pressed;
        self.pressed = pressed;
        if was_pressed && !pressed {
            self.release_bounce_ms = 1;
        } else if pressed {
            self.release_bounce_ms = 0;
        }
        true
    }

    pub fn trigger_drop_burst(&mut self) {
        self.drop_burst_ms = 1;
    }

    pub fn is_animating(&self) -> bool {
        let hover_target = if self.hovered { 1.0 } else { 0.0 };
        let press_target = if self.pressed { 1.0 } else { 0.0 };
        (self.hover_t - hover_target).abs() > 0.005
            || (self.press_t - press_target).abs() > 0.005
            || self.release_bounce_ms > 0
            || self.drop_burst_ms > 0
    }

    pub fn drop_burst_progress(&self) -> Option<f32> {
        if self.drop_burst_ms == 0 {
            None
        } else {
            Some((self.drop_burst_ms as f32 / 560.0).clamp(0.0, 1.0))
        }
    }

    /// 10 partikel selebrasi drop file deterministik (hijau & putih).
    pub fn drop_particles() -> [DropBurstParticle; 10] {
        [
            DropBurstParticle { angle_rad: -2.75, speed_dip: 26.0, green: true, radius: 2.3 },
            DropBurstParticle { angle_rad: -2.25, speed_dip: 20.0, green: false, radius: 1.8 },
            DropBurstParticle { angle_rad: -1.75, speed_dip: 16.0, green: true, radius: 2.0 },
            DropBurstParticle { angle_rad: -1.35, speed_dip: 16.0, green: false, radius: 1.7 },
            DropBurstParticle { angle_rad: -0.85, speed_dip: 21.0, green: true, radius: 2.2 },
            DropBurstParticle { angle_rad: -0.35, speed_dip: 27.0, green: false, radius: 1.9 },
            DropBurstParticle { angle_rad: 0.40, speed_dip: 28.0, green: true, radius: 2.4 },
            DropBurstParticle { angle_rad: 1.05, speed_dip: 22.0, green: false, radius: 1.8 },
            DropBurstParticle { angle_rad: 2.10, speed_dip: 22.0, green: true, radius: 2.1 },
            DropBurstParticle { angle_rad: 2.75, speed_dip: 28.0, green: false, radius: 1.9 },
        ]
    }

    pub fn tick(&mut self, dt_ms: u32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.hover_t = if self.hovered { 1.0 } else { 0.0 };
            self.press_t = 0.0;
            self.release_bounce_ms = 0;
            self.drop_burst_ms = 0;
            self.scale = 1.0;
            return false;
        }
        let dt = dt_ms as f32;

        // Hover masuk 140 ms, hover keluar 200 ms
        if self.hovered {
            self.hover_t = (self.hover_t + dt / 140.0).min(1.0);
        } else {
            self.hover_t = (self.hover_t - dt / 200.0).max(0.0);
        }

        // Press squish 90 ms ke 0.93x
        if self.pressed {
            self.press_t = (self.press_t + dt / 90.0).min(1.0);
        } else {
            self.press_t = (self.press_t - dt / 90.0).max(0.0);
        }

        // Release elastic bounce 260 ms
        let mut release_mult = 1.0_f32;
        if self.release_bounce_ms > 0 {
            self.release_bounce_ms = self.release_bounce_ms.saturating_add(dt_ms);
            if self.release_bounce_ms >= 260 {
                self.release_bounce_ms = 0;
            } else {
                let t = self.release_bounce_ms as f32 / 260.0;
                // Dari 0.93 -> 1.0 dengan kurva elastic_pop (overshoot tipis ~1.015)
                let pop = AyaCurves::elastic_pop(t);
                release_mult = 0.93 + 0.07 * pop;
            }
        }

        // Drop recoil 560 ms (mengembang elastis 1.06 -> 1.0)
        let mut drop_mult = 1.0_f32;
        if self.drop_burst_ms > 0 {
            self.drop_burst_ms = self.drop_burst_ms.saturating_add(dt_ms);
            if self.drop_burst_ms >= 560 {
                self.drop_burst_ms = 0;
            } else {
                let t = self.drop_burst_ms as f32 / 560.0;
                drop_mult = 1.0 + 0.06 * (-5.0 * t).exp() * (t * PI * 3.0).sin();
            }
        }

        let hover_scale = 1.0 + 0.022 * AyaCurves::ease_out_cubic(self.hover_t);
        let press_scale = if self.release_bounce_ms > 0 {
            release_mult
        } else {
            1.0 - 0.07 * AyaCurves::ease_out_cubic(self.press_t)
        };
        self.scale = (hover_scale * press_scale * drop_mult).clamp(0.91, 1.09);
        self.is_animating()
    }
}

/// Mesin `ThinGlance` (untuk `ThinNotch` tiap ~60s) & `MinimalPeek` (untuk Garis Bloom tiap 100–180s).
#[derive(Debug, Clone)]
pub struct PeriodicPeekState {
    rng: XorShift64,
    pub active: bool,
    pub is_minimal_peek: bool,
    pub elapsed_ms: u32,
    pub duration_ms: u32,
    pub thin_cooldown_secs: u32,
    pub minimal_cooldown_secs: u32,
}

impl Default for PeriodicPeekState {
    fn default() -> Self {
        Self::new(0x50EE_4B10_2026_1212)
    }
}

impl PeriodicPeekState {
    pub fn new(seed: u64) -> Self {
        let mut rng = XorShift64::new(seed);
        let thin_cd = (60.0 * (0.85 + rng.next_f32() * 0.30)) as u32;
        let min_cd = 100 + (rng.next_f32() * 80.0) as u32;
        Self {
            rng,
            active: false,
            is_minimal_peek: false,
            elapsed_ms: 0,
            duration_ms: 4_200,
            thin_cooldown_secs: thin_cd,
            minimal_cooldown_secs: min_cd,
        }
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.elapsed_ms = 0;
    }

    pub fn tick_second(&mut self, is_thin: bool, is_minimal_quiet: bool, can_peek: bool) -> bool {
        if !can_peek {
            self.cancel();
            return false;
        }
        if self.active {
            return true;
        }
        if is_thin {
            if self.thin_cooldown_secs <= 1 {
                self.active = true;
                self.is_minimal_peek = false;
                self.elapsed_ms = 0;
                self.duration_ms = 4_500;
                self.thin_cooldown_secs = (60.0 * (0.85 + self.rng.next_f32() * 0.30)) as u32;
                return true;
            }
            self.thin_cooldown_secs -= 1;
        } else if is_minimal_quiet {
            if self.minimal_cooldown_secs <= 1 {
                self.active = true;
                self.is_minimal_peek = true;
                self.elapsed_ms = 0;
                self.duration_ms = 4_200;
                self.minimal_cooldown_secs = 100 + (self.rng.next_f32() * 80.0) as u32;
                return true;
            }
            self.minimal_cooldown_secs -= 1;
        }
        false
    }

    pub fn tick_frame(&mut self, dt_ms: u32) -> bool {
        if !self.active {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        if self.elapsed_ms >= self.duration_ms {
            self.cancel();
            return false;
        }
        true
    }

    /// Faktor transparansi/ekspansi peek (`0.0..=1.0`).
    pub fn factor(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t = self.elapsed_ms as f32;
        let dur = self.duration_ms.max(800) as f32;
        if t < 380.0 {
            AyaCurves::open_spring(t / 380.0)
        } else if t > dur - 340.0 {
            let rem = ((dur - t) / 340.0).max(0.0);
            1.0 - AyaCurves::close_spring(1.0 - rem)
        } else {
            1.0
        }
    }
}

/// Transisi geser vertikal cubic ease-out saat baris lirik aktif berganti di kapsul Idle.
#[derive(Debug, Clone, Default)]
pub struct LyricSlideState {
    pub last_line: String,
    pub slide_t: f32,
}

impl LyricSlideState {
    pub fn sync_line(&mut self, line: &str) -> bool {
        if self.last_line != line {
            self.last_line = line.to_string();
            self.slide_t = 0.0;
            true
        } else {
            false
        }
    }

    pub fn tick(&mut self, dt_ms: u32, reduced_motion: bool) -> bool {
        if self.slide_t >= 1.0 {
            return false;
        }
        if reduced_motion {
            self.slide_t = 1.0;
            return false;
        }
        self.slide_t = (self.slide_t + dt_ms as f32 / 260.0).min(1.0);
        self.slide_t < 1.0
    }

    /// Offset vertikal dalam DIP (`+7.0 -> 0.0`) & opasitas (`0.2 -> 1.0`).
    pub fn offset_and_alpha(&self) -> (f32, f32) {
        let e = AyaCurves::ease_out_cubic(self.slide_t);
        ((1.0 - e) * 7.0, 0.25 + 0.75 * e)
    }
}

/// Detail warna lengkap ala Color Picker Pro (`#HEX`, `RGB`, `HSL`, `CMYK`, & kontras WCAG `Aa`).
#[derive(Debug, Clone, PartialEq)]
pub struct ColorDetails {
    pub hex: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub rgb_str: String,
    pub hsl_str: String,
    pub cmyk_str: String,
    /// Rasio kontras WCAG terbaik terhadap teks putih/hitam (mis. `6.1`).
    pub best_contrast: f32,
    pub prefer_white_text: bool,
    pub wcag_grade: &'static str,
}

impl ColorDetails {
    pub fn from_hex(raw: &str) -> Option<Self> {
        let clean = raw.trim().trim_start_matches('#');
        if clean.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);

        let rf = f32::from(r) / 255.0;
        let gf = f32::from(g) / 255.0;
        let bf = f32::from(b) / 255.0;
        let max_c = rf.max(gf).max(bf);
        let min_c = rf.min(gf).min(bf);
        let delta = max_c - min_c;
        let l = (max_c + min_c) * 0.5;
        let s = if delta < 1e-6 {
            0.0
        } else {
            delta / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6)
        };
        let mut h = if delta < 1e-6 {
            0.0
        } else if (max_c - rf).abs() < 1e-6 {
            60.0 * (((gf - bf) / delta) % 6.0)
        } else if (max_c - gf).abs() < 1e-6 {
            60.0 * (((bf - rf) / delta) + 2.0)
        } else {
            60.0 * (((rf - gf) / delta) + 4.0)
        };
        if h < 0.0 {
            h += 360.0;
        }

        let k = 1.0 - max_c;
        let (c, m, y) = if k >= 0.9999 {
            (0.0, 0.0, 0.0)
        } else {
            ((1.0 - rf - k) / (1.0 - k), (1.0 - gf - k) / (1.0 - k), (1.0 - bf - k) / (1.0 - k))
        };

        // Relative luminance WCAG 2.1
        let lin = |u: f32| {
            if u <= 0.03928 {
                u / 12.92
            } else {
                ((u + 0.055) / 1.055).powf(2.4)
            }
        };
        let lum = 0.2126 * lin(rf) + 0.7152 * lin(gf) + 0.0722 * lin(bf);
        let vs_white = 1.05 / (lum + 0.05);
        let vs_black = (lum + 0.05) / 0.05;
        let (best_contrast, prefer_white_text) = if vs_white >= vs_black {
            (vs_white, true)
        } else {
            (vs_black, false)
        };
        let wcag_grade = if best_contrast >= 7.0 {
            "AAA"
        } else if best_contrast >= 4.5 {
            "AA"
        } else {
            "AA+"
        };

        Some(Self {
            hex,
            r,
            g,
            b,
            rgb_str: format!("rgb({r}, {g}, {b})"),
            hsl_str: format!(
                "hsl({}°, {}%, {}%)",
                h.round() as i32,
                (s * 100.0).round() as i32,
                (l * 100.0).round() as i32
            ),
            cmyk_str: format!(
                "{}%, {}%, {}%, {}%",
                (c * 100.0).round() as i32,
                (m * 100.0).round() as i32,
                (y * 100.0).round() as i32,
                (k * 100.0).round() as i32
            ),
            best_contrast,
            prefer_white_text,
            wcag_grade,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aya_asymmetric_curves_match_open_overshoot_and_close_critical_damping() {
        assert_eq!(AyaCurves::open_spring(0.0), 0.0);
        assert_eq!(AyaCurves::open_spring(1.0), 1.0);
        let mid_open = AyaCurves::open_spring(0.65);
        assert!(mid_open > 1.0 && mid_open <= 1.035, "open overshoot={mid_open}");

        let mut prev = 0.0;
        for i in 1..=20 {
            let v = AyaCurves::close_spring(i as f32 / 20.0);
            assert!(v >= prev - 1e-4 && v <= 1.0, "close must be monotonic no-bounce: {v}");
            prev = v;
        }
        assert!(AyaCurves::elastic_pop(0.55) > 1.05, "elastic pop should overshoot at mid-late phase");
        assert!(AyaCurves::interrupt_duration_ms(460.0, 0.25, 1.0) < 250.0);
    }

    #[test]
    fn ambient_center_eyes_fades_blinks_and_shows_hai_every_third_visit() {
        let mut eyes = AmbientCenterEyesState::new(42);
        eyes.trigger_now(false); // visit 1
        assert_eq!(eyes.visit_count, 1);
        eyes.tick(1_500, true, None, false);
        let r1 = eyes.render_state().expect("active");
        assert!(!r1.show_smile_hai, "visit 1 bukan Hai!");

        eyes.trigger_now(false); // visit 2
        eyes.trigger_now(false); // visit 3!
        assert_eq!(eyes.visit_count, 3);
        eyes.tick(1_400, true, None, false);
        let r3 = eyes.render_state().expect("visit 3 active");
        assert!(r3.show_smile_hai && r3.smile_alpha > 0.9, "visit 3 harus tampil senyum Hai!");
    }

    #[test]
    fn tactile_capsule_squishes_to_93_pct_on_press_and_bounces_on_release() {
        let mut tac = TactileCapsuleState::default();
        tac.set_pressed(true);
        for _ in 0..8 {
            tac.tick(16, false);
        }
        assert!(tac.scale <= 0.94 && tac.scale >= 0.92, "press squish={}", tac.scale);

        tac.set_pressed(false);
        let mut max_s = 0.0_f32;
        for _ in 0..20 {
            tac.tick(16, false);
            max_s = max_s.max(tac.scale);
        }
        assert!(max_s > 1.001, "elastic bounce should overshoot slightly: {max_s}");
    }

    #[test]
    fn color_details_computes_rgb_hsl_cmyk_and_wcag_contrast() {
        let c = ColorDetails::from_hex("#004FF5").expect("valid hex");
        assert_eq!(c.rgb_str, "rgb(0, 79, 245)");
        assert!(c.best_contrast > 5.5 && c.best_contrast < 7.0, "contrast={}", c.best_contrast);
        assert!(c.prefer_white_text);
    }
}
