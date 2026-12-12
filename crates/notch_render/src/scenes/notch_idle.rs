// [Diubah oleh Gemini - 2026-12-13] Live Lyrics Ticker lebih lega (hingga 54 karakter & 460 dip) tanpa terpotong dini + 5 bentuk Idle Notch & Bloom Glass Island

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use crate::widgets::draw_equalizer_bars;
use notch_core::aya_idle::{
    CenterEyesRender, TactileCapsuleState, INTRO_HELLO_HEIGHT_DIP, INTRO_HELLO_WIDTH_DIP,
};
use notch_core::companion::{ActivityContext, CompanionMood, CompanionSpeech, EyeExpression};
use notch_core::interaction::DragDodgePhase;
use notch_core::layout::{
    solve_bloom_base_rect, solve_bloom_line_rect, solve_idle_geometry, IdleGeometry, RectF,
};
use notch_core::navigation::ShellState;
use notch_core::settings::{
    HorizontalAnchor, IdleSlot, NotchShape, NotifUiStyle, StatusRingSource,
};
use notch_core::theme::{Rgba, ThemePalette};
use std::f32::consts::PI;

/// Hasil geometri idle aktual (sudah memperhitungkan offset Drag-Aside, gaya notif, & pendar luar bloom) untuk hit-testing & `SetWindowRgn` Win32.
#[derive(Debug, Clone)]
pub struct IdleRenderBounds {
    pub primary: RectF,
    pub secondary: Option<RectF>,
    pub extra: Option<RectF>,
    pub corner_radius: f32,
    pub concave_ear_radius: f32,
    pub is_anchored: bool,
    /// Padding pendar luar (`> 0` hanya saat notif edge-bloom aktif) agar `SetWindowRgn` tidak memotong halo cahaya, sementara `contains()` tetap ketat di kapsul inti.
    pub bloom_pad: f32,
}

impl IdleRenderBounds {
    /// Daftar kontur interaktif `(RectF, corner_radius)` dalam DIP lokal jendela.
    /// Mencakup jembatan tepi atas (Fitts's Law) HANYA selebar kapsul saat di jangkar atas (`is_anchored && y <= 14 dip`),
    /// sehingga luar kapsul dan bekas posisi saat Drag-Aside 100% klik-tembus ke aplikasi di bawahnya.
    pub fn hit_shapes(&self) -> Vec<(RectF, f32)> {
        let mut out = Vec::with_capacity(5);
        let anchored = self.is_anchored;
        let push_capsule = |out: &mut Vec<(RectF, f32)>, r: RectF, radius: f32, ear: f32| {
            let x = (r.x - ear).max(0.0);
            let w = r.w + ear * 2.0;
            let eff_h = if anchored && r.h <= 10.0 && r.y <= 14.0 {
                if r.y <= 0.5 {
                    r.h.max(10.0)
                } else {
                    (r.bottom().max(14.0) - r.y).max(r.h)
                }
            } else {
                r.h
            };
            let eff_r = if ear > 0.0 { 0.0 } else { radius.min(eff_h * 0.5) };
            out.push((RectF::new(x, r.y, w, eff_h), eff_r));
            if anchored && r.y > 0.0 && r.y <= 14.0 {
                let inset = (eff_r * 0.35).min(r.w * 0.25);
                let bw = (r.w - inset * 2.0).max(16.0);
                out.push((RectF::new(r.x + inset, 0.0, bw, r.y + 4.0), 0.0));
            }
        };
        push_capsule(&mut out, self.primary, self.corner_radius, self.concave_ear_radius);
        if let Some(sec) = self.secondary {
            push_capsule(&mut out, sec, self.corner_radius, 0.0);
        }
        if let Some(badge) = self.extra {
            out.push((badge, 10.0));
        }
        out
    }

    /// Kontur wilayah piksel untuk `SetWindowRgn` DWM: menyertakan margin halo bloom ketika notifikasi edge-bloom aktif
    /// agar pendar warna di sekeliling kapsul tampil halus tanpa terpotong tepi kaku.
    pub fn region_shapes(&self) -> Vec<(RectF, f32)> {
        let mut out = self.hit_shapes();
        if self.bloom_pad > 0.5 {
            let pad = self.bloom_pad;
            let expand_bloom = |r: RectF, rad: f32| {
                let nx = (r.x - pad).max(0.0);
                let ny = (r.y - pad * 0.72).max(0.0);
                let nw = r.w + (r.x - nx) + pad;
                let nh = r.h + (r.y - ny) + pad * 1.1;
                let nr = (rad + pad * 0.75).min(nh * 0.5);
                (RectF::new(nx, ny, nw, nh), nr)
            };
            out.push(expand_bloom(self.primary, self.corner_radius));
            if let Some(sec) = self.secondary {
                out.push(expand_bloom(sec, self.corner_radius));
            }
        }
        out
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.hit_shapes().into_iter().any(|(r, _)| r.contains(x, y))
    }
}

/// Merender state Idle untuk semua 5 bentuk + 5 gaya UI notifikasi minimalis yang menyatu dengan kapsul idle.
pub fn render_idle(
    c: &Canvas<'_>,
    canvas_w: f32,
    state: &ShellState,
    p: &ThemePalette,
) -> IdleRenderBounds {
    render_idle_with_y_offset(c, canvas_w, state, p, 0.0)
}

/// Sama seperti `render_idle`, dengan tambahan pergeseran vertikal untuk pratinjau di jendela Settings.
pub fn render_idle_with_y_offset(
    c: &Canvas<'_>,
    canvas_w: f32,
    state: &ShellState,
    p: &ThemePalette,
    extra_y: f32,
) -> IdleRenderBounds {
    let live_wings = state.music_playing || state.cam_active || state.mic_active;
    let shape = state.settings.effective_shape();
    let bloom_beat = state.bloom_beat_level.clamp(0.0, 1.0);
    let mut geo = solve_idle_geometry(
        canvas_w,
        &state.settings,
        live_wings,
        if shape == NotchShape::Minimal {
            bloom_beat
        } else {
            state.beat_level
        },
    );
    let is_anchored = state.drag.can_expand_menu();

    let (ox, oy) = state.drag.offset_xy();
    let total_oy = oy + extra_y;
    if ox.abs() > 0.05 || total_oy.abs() > 0.05 {
        geo = translate_idle(geo, ox, total_oy);
    }

    // --- 0. Animasi Startup Cursive `"hello"` (melebar mulus ke 372 DIP khas Aya Notch) ---
    if is_anchored && state.intro_hello.active {
        let scale = f32::from(state.settings.scale_percent) / 100.0;
        let ef = state.intro_hello.expand_factor();
        let target_w = (INTRO_HELLO_WIDTH_DIP * scale).min(canvas_w - 32.0);
        let target_h = INTRO_HELLO_HEIGHT_DIP * scale;
        let cur_w = geo.primary.w + (target_w - geo.primary.w) * ef;
        let cur_h = geo.primary.h + (target_h - geo.primary.h) * ef;
        let cur_x = (canvas_w - cur_w) * 0.5 + ox;
        let cur_y = (if shape == NotchShape::Attached { 0.0 } else { 6.0 * scale }) + total_oy;
        let r = RectF::new(cur_x, cur_y, cur_w, cur_h);
        let rad = if shape == NotchShape::Attached {
            (18.0 * scale).min(cur_h * 0.5)
        } else {
            cur_h * 0.5
        };
        if shape == NotchShape::Attached {
            c.draw_attached_notch(r, rad, 12.0 * scale, p.shell_bg, p.shell_border);
        } else {
            draw_capsule_shell(c, r, rad, p);
        }
        let op = state.intro_hello.text_opacity();
        let prog = state.intro_hello.stroke_progress();
        if op > 0.02 && prog > 0.01 {
            let word_h = (cur_h * 0.66).clamp(18.0, 32.0 * scale);
            let word_w = (word_h * 3.35).min(cur_w - 36.0);
            let word_r = RectF::new(
                r.center_x() - word_w * 0.5,
                r.center_y() - word_h * 0.5,
                word_w,
                word_h,
            );
            c.draw_cursive_hello(word_r, prog, op, Rgba::from_hex(0xFAFAFA, 1.0));
        }
        return IdleRenderBounds {
            primary: r,
            secondary: None,
            extra: None,
            corner_radius: rad,
            concave_ear_radius: if shape == NotchShape::Attached { 12.0 * scale } else { 0.0 },
            is_anchored,
            bloom_pad: 0.0,
        };
    }

    // --- 0b. Fisika Taktil Kapsul (Hover 1.022x, Press Squish 0.93x, Elastic Bounce, Drop Recoil) ---
    let tac_scale = if is_anchored && shape != NotchShape::Minimal {
        state.tactile.scale
    } else {
        1.0
    };
    if (tac_scale - 1.0).abs() > 0.002 {
        geo.primary = scale_rect_centered(geo.primary, tac_scale, shape == NotchShape::Attached);
    }

    // Bila notifikasi Companion aktif & tidak sedang digeser (Drag-Aside):
    // Gaya `SideWing` menjaga kapsul idle utama UTUH 100% lalu memekarkan sayap mini di samping kanan;
    // 4 gaya lainnya tetap memakai tinggi & cangkang OLED yang identik 100% dengan kapsul idle!
    if is_anchored && state.companion.is_speaking() {
        if let Some(speech) = &state.companion.speech {
            if state.settings.notif_ui_style != NotifUiStyle::SideWing
                || shape == NotchShape::Minimal
            {
                return render_minimal_notif_capsule(
                    c,
                    canvas_w,
                    &geo,
                    shape,
                    speech,
                    state,
                    p,
                    ox,
                    total_oy,
                );
            }
        }
    }

    // Mode Auto-Idle Bloom (morph mulus dari kapsul idle -> Garis Bloom Glass Island di tepi atas y=0)
    let bloom_alpha_live = state.bloom_beat_alpha.clamp(0.0, 1.0);
    let bloom_base = solve_bloom_base_rect(canvas_w, &state.settings).translate(ox, total_oy);
    let bloom_full =
        solve_bloom_line_rect(canvas_w, &state.settings, bloom_beat).translate(ox, total_oy);
    let morph_t = if is_anchored && shape != NotchShape::Minimal {
        state.idle_bloom_spring.value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if morph_t > 0.015 {
        if morph_t >= 0.97 {
            c.draw_bloom_line(bloom_base, bloom_full, bloom_alpha_live, p.accent_green, 1.0);
            return IdleRenderBounds {
                primary: bloom_full,
                secondary: None,
                extra: None,
                corner_radius: 0.0,
                concave_ear_radius: 0.0,
                is_anchored,
                bloom_pad: 0.0,
            };
        }
        // Transisi morph halus antara kapsul OLED & Garis Bloom Glass Island tepi atas
        let ease = morph_t * morph_t * (3.0 - 2.0 * morph_t);
        let cur = lerp_rect(geo.primary, bloom_full, ease);
        let cur_r = cur.h * 0.5 * (1.0 - ease);
        let shell_alpha = (1.0 - (morph_t / 0.68).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        if shell_alpha > 0.02 {
            c.fill_rounded_rect(cur, cur_r, p.shell_bg.with_alpha(p.shell_bg.a * shell_alpha));
            if p.shell_border.a > 0.01 {
                c.stroke_rounded_rect(
                    cur,
                    cur_r,
                    0.85,
                    p.shell_border.with_alpha(p.shell_border.a * shell_alpha),
                );
            }
        }
        let bloom_fade = ((morph_t - 0.16) / 0.64).clamp(0.0, 1.0);
        if bloom_fade > 0.02 {
            let cur_base = lerp_rect(geo.primary, bloom_base, ease);
            let line_base = RectF::new(cur_base.x, cur_base.y, cur_base.w, bloom_base.h);
            let line_beat = RectF::new(cur.x, cur.y, cur.w, bloom_full.h);
            c.draw_bloom_line(
                line_base,
                line_beat,
                bloom_alpha_live,
                p.accent_green,
                bloom_fade,
            );
        }
        return IdleRenderBounds {
            primary: cur,
            secondary: None,
            extra: None,
            corner_radius: cur_r,
            concave_ear_radius: 0.0,
            is_anchored,
            bloom_pad: 0.0,
        };
    }

    // --- 0c. PeriodicPeek (MinimalPeek tiap 100-180s & ThinGlance tiap ~60s) ---
    if is_anchored && state.periodic_peek.active && !state.companion.is_speaking() {
        let pf = state.periodic_peek.factor().clamp(0.0, 1.0);
        if pf > 0.04 {
            let scale = f32::from(state.settings.scale_percent) / 100.0;
            let peek_w = (218.0 * scale).min(canvas_w - 32.0);
            let peek_h = 26.0 * scale;
            let cur_w = geo.primary.w + (peek_w - geo.primary.w) * pf;
            let cur_h = geo.primary.h.max(8.0) + (peek_h - geo.primary.h.max(8.0)) * pf;
            let cur_x = (canvas_w - cur_w) * 0.5 + ox;
            let cur_y = (if shape == NotchShape::Attached { 0.0 } else { 5.0 * scale }) + total_oy;
            let r = RectF::new(cur_x, cur_y, cur_w, cur_h);
            let rad = cur_h * 0.5;
            draw_capsule_shell(c, r, rad, p);
            if pf > 0.35 {
                let a = ((pf - 0.35) / 0.65).clamp(0.0, 1.0);
                let txt = format!(
                    "{}  ·  {}%  ·  {}",
                    state.live_clock, state.battery_pct, state.next_prayer
                );
                c.draw_text(
                    &txt,
                    r.inset(6.0),
                    10.5 * scale,
                    TextWeight::SemiBold,
                    TextAlign::Center,
                    p.text_primary.with_alpha(a),
                );
            }
            return IdleRenderBounds {
                primary: r,
                secondary: None,
                extra: None,
                corner_radius: rad,
                concave_ear_radius: 0.0,
                is_anchored,
                bloom_pad: 0.0,
            };
        }
    }

    // --- 0d. Live Lyrics Ticker di Kapsul Idle ala Aya Notch Pro (saat musik aktif + lirik tersedia!) ---
    if is_anchored
        && shape != NotchShape::Minimal
        && shape != NotchShape::DualNotch
        && state.music_playing
        && state.settings.idle_lyrics_enabled
        && !state.companion.is_speaking()
        && !state.idle_bloom_active
    {
        if let Some(lyric) = state.current_lyric_line() {
            if !lyric.trim().is_empty() {
                let scale = f32::from(state.settings.scale_percent) / 100.0;
                let max_chars = 54usize;
                let char_cnt = lyric.chars().count().min(max_chars) as f32;
                let lw = (92.0 + char_cnt * 6.35).clamp(232.0, 460.0) * scale;
                let lw = lw.min(canvas_w - 32.0);
                let lx = (canvas_w - lw) * 0.5 + ox;
                let lr = RectF::new(lx, geo.primary.y, lw, geo.primary.h);
                let lrad = if shape == NotchShape::Attached {
                    geo.corner_radius
                } else {
                    lr.h * 0.5
                };
                if shape == NotchShape::Attached {
                    c.draw_attached_notch(lr, lrad, geo.concave_ear_radius, p.shell_bg, p.shell_border);
                } else {
                    draw_capsule_shell_living(c, lr, lrad, state, p, is_anchored);
                }
                let (dy, l_alpha) = state.lyric_slide.offset_and_alpha();
                let ic_sz = (lr.h * 0.46).clamp(11.0, 14.0);
                draw_icon(
                    c,
                    IconKind::Music,
                    RectF::new(lr.x + 11.0 * scale, lr.center_y() - ic_sz * 0.5, ic_sz, ic_sz),
                    p.accent_green,
                );
                let eq_w = 18.0 * scale;
                draw_equalizer_bars(
                    c,
                    RectF::new(lr.right() - 11.0 * scale - eq_w, lr.center_y() - 5.5, eq_w, 11.0),
                    state.beat_level,
                    p.accent_green,
                );
                let tx = lr.x + 11.0 * scale + ic_sz + 7.0;
                let tw = (lr.right() - 11.0 * scale - eq_w - 7.0 - tx).max(40.0);
                let shown: String = if lyric.chars().count() > max_chars {
                    format!("{}…", lyric.chars().take(max_chars - 1).collect::<String>())
                } else {
                    lyric.to_string()
                };
                c.draw_text(
                    &shown,
                    RectF::new(tx, lr.y + dy, tw, lr.h),
                    (if lr.h <= 26.0 { 10.6 } else { 11.6 }) * scale,
                    TextWeight::SemiBold,
                    TextAlign::Center,
                    p.text_primary.with_alpha(l_alpha),
                );
                draw_drop_burst_particles(c, lr, state, p);
                return IdleRenderBounds {
                    primary: lr,
                    secondary: None,
                    extra: None,
                    corner_radius: lrad,
                    concave_ear_radius: if shape == NotchShape::Attached {
                        geo.concave_ear_radius
                    } else {
                        0.0
                    },
                    is_anchored,
                    bloom_pad: 0.0,
                };
            }
        }
    }

    match shape {
        NotchShape::Minimal => {
            c.draw_bloom_line(bloom_base, bloom_full, bloom_alpha_live, p.accent_green, 1.0);
            return IdleRenderBounds {
                primary: bloom_full,
                secondary: None,
                extra: None,
                corner_radius: 0.0,
                concave_ear_radius: 0.0,
                is_anchored,
                bloom_pad: 0.0,
            };
        }
        NotchShape::Attached => {
            c.draw_attached_notch(
                geo.primary,
                geo.corner_radius,
                geo.concave_ear_radius,
                p.shell_bg,
                p.shell_border,
            );
        }
        NotchShape::DualNotch => {
            draw_capsule_shell_living(c, geo.primary, geo.corner_radius, state, p, is_anchored);
            if let Some(sec) = geo.secondary {
                draw_capsule_shell(c, sec, geo.corner_radius, p);
                render_secondary_dual(c, sec, state, p);
            }
        }
        NotchShape::Floating | NotchShape::ThinNotch => {
            draw_capsule_shell_living(c, geo.primary, geo.corner_radius, state, p, is_anchored);
        }
    }

    // Isi 3 slot bersih bergaya Aya (atau Center-Stage IdleEyes + "Hai!" yang mengambil alih tengah kapsul secara berkala!)
    let center_eyes_vis = if is_anchored && shape != NotchShape::DualNotch {
        state.center_eyes.render_state()
    } else {
        None
    };
    let slot_fade = center_eyes_vis.map_or(1.0, |ce| (1.0 - ce.presence).clamp(0.0, 1.0));

    if shape == NotchShape::DualNotch {
        draw_battery_slot(
            c,
            RectF::new(geo.primary.x + 10.0, geo.primary.y, 76.0, geo.primary.h),
            state,
            p,
        );
        c.draw_text(
            &state.live_clock,
            RectF::new(geo.primary.x + 88.0, geo.primary.y, 76.0, geo.primary.h),
            14.0,
            TextWeight::Bold,
            TextAlign::Right,
            p.text_primary,
        );
    } else if slot_fade > 0.08 {
        if shape == NotchShape::ThinNotch {
            draw_slot(c, state.settings.idle_left, geo.slot_left, state, p, 11.0, TextAlign::Left);
            draw_slot(c, state.settings.idle_center, geo.slot_center, state, p, 12.0, TextAlign::Center);
            draw_slot(c, state.settings.idle_right, geo.slot_right, state, p, 11.0, TextAlign::Right);
        } else {
            draw_slot(c, state.settings.idle_left, geo.slot_left, state, p, 12.0, TextAlign::Left);
            draw_slot(c, state.settings.idle_center, geo.slot_center, state, p, 14.5, TextAlign::Center);
            draw_slot(c, state.settings.idle_right, geo.slot_right, state, p, 11.5, TextAlign::Right);
        }
        // Saat Center-Stage Eyes sedang fade-in, tutup slot dengan veil hitam OLED halus sesuai `presence`
        if let Some(ce) = center_eyes_vis {
            let veil_a = (ce.presence * 0.96).clamp(0.0, 0.98);
            c.fill_rounded_rect(geo.primary.inset(1.0), (geo.corner_radius - 1.0).max(2.0), p.shell_bg.with_alpha(veil_a));
        }
    }

    if let Some(ce) = center_eyes_vis {
        draw_aya_center_eyes(c, geo.primary, ce, state.settings.scale_percent);
    }

    // Partikel selebrasi drop file hijau-putih di sekitar kapsul
    draw_drop_burst_particles(c, geo.primary, state, p);

    // Gaya 2 (`SideWing`): kapsul idle utama UTUH 100%, sayap mini OLED identik mekar tepat di sebelah kanan!
    let mut secondary_bounds = geo.secondary;
    let mut wing_bloom_pad = 0.0_f32;
    if is_anchored && state.companion.is_speaking() {
        if let Some(speech) = &state.companion.speech {
            if state.settings.notif_ui_style == NotifUiStyle::SideWing {
                if let Some((wing, has_bloom)) =
                    render_side_wing_pill(c, canvas_w, &geo, speech, state, p)
                {
                    secondary_bounds = Some(wing);
                    if has_bloom {
                        wing_bloom_pad = 11.0 * (f32::from(state.settings.scale_percent) / 100.0);
                    }
                }
            }
        }
    }

    // Indikator Drag-Aside saat sedang ditarik atau tertahan menunggu auto-return
    let mut extra_badge: Option<RectF> = None;
    match state.drag.phase {
        DragDodgePhase::Dragging { .. } => {
            c.stroke_rounded_rect(
                geo.primary,
                geo.corner_radius,
                1.5,
                p.accent_blue.with_alpha(0.88),
            );
        }
        DragDodgePhase::Holding { remaining_ms, .. } => {
            if let Some(frac) = state.drag.hold_progress() {
                let inset = geo.corner_radius.max(15.0);
                let bar_w = (geo.primary.w - inset * 2.0).max(20.0);
                let bar_x = geo.primary.x + inset;
                let bar_y = geo.primary.bottom() - 2.6;
                c.fill_rounded_rect(
                    RectF::new(bar_x, bar_y, bar_w * frac, 2.0),
                    1.0,
                    p.accent_amber,
                );
                let secs = format!("{:.1}s", (remaining_ms as f32) / 1000.0);
                let badge = RectF::new(
                    geo.primary.right() + 6.0,
                    geo.primary.center_y() - 10.0,
                    38.0,
                    20.0,
                );
                extra_badge = Some(badge);
                c.fill_rounded_rect(badge, 10.0, p.shell_bg);
                c.stroke_rounded_rect(badge, 10.0, 1.0, p.accent_amber.with_alpha(0.65));
                c.draw_text(
                    &secs,
                    badge,
                    10.0,
                    TextWeight::SemiBold,
                    TextAlign::Center,
                    p.accent_amber,
                );
            }
        }
        _ => {}
    }

    IdleRenderBounds {
        primary: geo.primary,
        secondary: secondary_bounds,
        extra: extra_badge,
        corner_radius: geo.corner_radius,
        concave_ear_radius: geo.concave_ear_radius,
        is_anchored,
        bloom_pad: wing_bloom_pad,
    }
}

/// Menentukan warna aksen isi, warna bloom tepi (opsional sesuai Pengaturan), dan ikon notifikasi.
fn resolve_notif_colors(
    speech: &CompanionSpeech,
    state: &ShellState,
    p: &ThemePalette,
) -> (Rgba, Option<Rgba>, IconKind) {
    let (default_accent, icon_kind) = mood_visuals(speech.mood, p);
    let accent = speech
        .custom_accent_hex
        .map(|hex| Rgba::from_hex(hex, 1.0))
        .unwrap_or(default_accent);
    let edge_bloom = if state.settings.notif_edge_bloom_enabled {
        let bloom = state
            .settings
            .notif_edge_bloom_mode
            .fixed_hex()
            .map(|hex| Rgba::from_hex(hex, 1.0))
            .unwrap_or(accent);
        Some(bloom)
    } else {
        None
    };
    (accent, edge_bloom, icon_kind)
}

/// Gaya 2 (`SideWing`): kapsul mini terpisah tepat di kanan kapsul idle (melebar adaptif + bloom tepi warna aplikasi).
fn render_side_wing_pill(
    c: &Canvas<'_>,
    canvas_w: f32,
    geo: &IdleGeometry,
    speech: &CompanionSpeech,
    state: &ShellState,
    p: &ThemePalette,
) -> Option<(RectF, bool)> {
    let scale = f32::from(state.settings.scale_percent) / 100.0;
    let t = state.companion.speech_spring.value.clamp(0.0, 1.0);
    if t <= 0.05 {
        return None;
    }
    let reveal = state.companion.speech_reveal.clamp(0.15, 1.0);
    let alpha = (t * reveal).clamp(0.0, 1.0);
    let (accent, edge_bloom, icon_kind) = resolve_notif_colors(speech, state, p);
    let bloom_intensity = (f32::from(state.settings.notif_edge_bloom_intensity) / 100.0) * t;
    let bloom_pulse = if state.settings.reduced_motion {
        0.92
    } else {
        0.84 + 0.16 * (state.companion.breath_phase * 1.4).sin().abs()
    };

    let anchor_right = geo.secondary.unwrap_or(geo.primary).right();
    let gap = 6.0 * scale;
    let label = &speech.micro_text;
    let est_w = (38.0 + (label.chars().count() as f32) * 6.55) * scale;
    let max_avail = (canvas_w - anchor_right - gap - 18.0 * scale).max(76.0);
    let target_w = est_w.clamp(96.0 * scale, max_avail.min(280.0 * scale));
    let w = (24.0 * scale + (target_w - 24.0 * scale) * t).min(max_avail);
    let h = geo.primary.h;
    let y = geo.primary.y;
    let rect = RectF::new(anchor_right + gap, y, w, h);
    let radius = h * 0.5;

    if let Some(bloom_col) = edge_bloom {
        c.draw_notif_edge_bloom_outer(rect, radius, bloom_col, bloom_intensity, bloom_pulse);
    }

    // Cangkang hitam OLED 100% identik dengan kapsul idle utama
    draw_capsule_shell(c, rect, radius, p);

    if t > 0.35 {
        let icon_sz = (h * 0.50).clamp(11.0, 14.5);
        let icon_r = RectF::new(
            rect.x + 9.0 * scale,
            rect.center_y() - icon_sz * 0.5,
            icon_sz,
            icon_sz,
        );
        draw_icon(c, icon_kind, icon_r, accent.with_alpha(alpha));

        let tx = icon_r.right() + 5.5 * scale;
        let tw = (rect.right() - tx - 9.0 * scale).max(16.0);
        let font_sz = if h <= 26.0 { 10.8 } else { 11.6 } * scale;
        c.draw_text(
            label,
            RectF::new(tx, rect.y, tw, rect.h),
            font_sz,
            TextWeight::SemiBold,
            TextAlign::Left,
            p.text_primary.with_alpha(alpha),
        );
    }

    if let Some(bloom_col) = edge_bloom {
        c.draw_notif_edge_bloom_rim(rect, radius, bloom_col, bloom_intensity, bloom_pulse);
    }

    Some((rect, edge_bloom.is_some()))
}

/// Merender 4 gaya UI notif 1-kapsul (`InlineMinimal`, `MicroWhisper`, `SplitPill`, `PulseDot`)
/// yang melebar secara adaptif untuk pesan panjang + pendar cahaya bloom tepi warna aplikasi (opsional).
#[allow(clippy::too_many_arguments)]
fn render_minimal_notif_capsule(
    c: &Canvas<'_>,
    canvas_w: f32,
    base_geo: &IdleGeometry,
    shape: NotchShape,
    speech: &CompanionSpeech,
    state: &ShellState,
    p: &ThemePalette,
    ox: f32,
    total_oy: f32,
) -> IdleRenderBounds {
    let scale = f32::from(state.settings.scale_percent) / 100.0;
    let style = state.settings.notif_ui_style;
    let t = state.companion.speech_spring.value.clamp(0.0, 1.0);
    let reveal = state.companion.speech_reveal.clamp(0.15, 1.0);
    let (accent, edge_bloom, icon_kind) = resolve_notif_colors(speech, state, p);
    let bloom_intensity = (f32::from(state.settings.notif_edge_bloom_intensity) / 100.0) * t;
    let bloom_pulse = if state.settings.reduced_motion {
        0.92
    } else {
        0.84 + 0.16 * (state.companion.breath_phase * 1.4).sin().abs()
    };

    // Tinggi IDENTIK 100% dengan kapsul idle aktif (hanya Minimal garis 7 DIP mekar jadi 24 DIP ramping!)
    let target_h = if shape == NotchShape::Minimal {
        24.0 * scale
    } else {
        base_geo.primary.h
    };
    let h = base_geo.primary.h + (target_h - base_geo.primary.h) * t;
    let is_thin = target_h <= 26.0 * scale;
    let font_sz = if is_thin { 11.0 } else { 12.0 } * scale;

    // Hitung lebar adaptif sesuai panjang pesan & gaya UI (melebar mulus untuk pesan panjang hingga ~560 DIP!)
    let target_w = match style {
        NotifUiStyle::MicroWhisper => {
            let est = (58.0 + (speech.micro_text.chars().count() as f32) * 6.55) * scale;
            est.clamp(base_geo.primary.w, 368.0 * scale)
        }
        NotifUiStyle::SplitPill => {
            // Kiri notif adaptif | pembatas tipis | kanan jam asli + mata
            let est = (130.0 + (speech.text.chars().count() as f32) * 6.55) * scale;
            est.clamp(268.0 * scale, 560.0 * scale)
        }
        NotifUiStyle::PulseDot => {
            let line_len = speech.text.chars().count()
                + speech.badge.as_ref().map_or(0, |b| b.chars().count() + 3);
            let est = (64.0 + (line_len as f32) * 6.45) * scale;
            est.clamp(228.0 * scale, 520.0 * scale)
        }
        NotifUiStyle::InlineMinimal | NotifUiStyle::SideWing => {
            let badge_extra = match &speech.badge {
                Some(b) => ((b.chars().count() as f32) * 6.4 + 14.0).clamp(38.0, 102.0),
                None => 0.0,
            };
            let est = (72.0 + badge_extra + (speech.text.chars().count() as f32) * 6.55) * scale;
            est.clamp(236.0 * scale, 540.0 * scale)
        }
    }
    .min((canvas_w - 48.0).max(base_geo.primary.w));

    let w = base_geo.primary.w + (target_w - base_geo.primary.w) * t;
    let base_y = match shape {
        NotchShape::Attached => 0.0,
        NotchShape::Minimal => 4.0 * scale,
        _ => base_geo.primary.y - total_oy,
    };
    let y = base_y + total_oy;
    let margin = 24.0 * scale;
    let x_home = match state.settings.anchor {
        HorizontalAnchor::Left => margin,
        HorizontalAnchor::Center => (canvas_w - w) * 0.5,
        HorizontalAnchor::Right => (canvas_w - w - margin).max(margin),
    };
    let rect = RectF::new(x_home + ox, y, w, h);
    let ear = if shape == NotchShape::Attached {
        base_geo.concave_ear_radius
    } else {
        0.0
    };
    let radius = if shape == NotchShape::Attached {
        base_geo.corner_radius
    } else {
        h * 0.5
    };

    // Lapisan bloom cahaya warna aplikasi di sekeliling tepi kapsul notifikasi (opsional via Pengaturan)
    if let Some(bloom_col) = edge_bloom {
        c.draw_notif_edge_bloom_outer(rect, radius, bloom_col, bloom_intensity, bloom_pulse);
    }

    // Cangkang hitam OLED 100% identik dengan kapsul idle
    if shape == NotchShape::Attached {
        c.draw_attached_notch(rect, radius, ear, p.shell_bg, p.shell_border);
    } else {
        draw_capsule_shell(c, rect, radius, p);
    }

    if t > 0.28 {
        let alpha = (((t - 0.28) / 0.72).clamp(0.0, 1.0) * reveal).clamp(0.0, 1.0);
        let pad_x = 11.0 * scale;
        let icon_sz = (h * 0.50).clamp(11.5, 14.5);
        let eyes_w = 19.0 * scale;
        let eyes_rect = RectF::new(rect.right() - pad_x - eyes_w, rect.y, eyes_w, rect.h);

        match style {
            NotifUiStyle::MicroWhisper => {
                // Kiri: ikon mikro | Tengah: teks ringkas adaptif | Kanan: mata hidup
                let icon_r = RectF::new(
                    rect.x + pad_x,
                    rect.center_y() - icon_sz * 0.5,
                    icon_sz,
                    icon_sz,
                );
                draw_icon(c, icon_kind, icon_r, accent.with_alpha(alpha));
                let tx = icon_r.right() + 5.0 * scale;
                let tw = (eyes_rect.x - tx - 5.0 * scale).max(24.0);
                c.draw_text(
                    &speech.micro_text,
                    RectF::new(tx, rect.y, tw, rect.h),
                    font_sz,
                    TextWeight::SemiBold,
                    TextAlign::Center,
                    p.text_primary.with_alpha(alpha),
                );
                draw_right_companion_indicator(c, eyes_rect, speech, state, p, accent, alpha);
            }
            NotifUiStyle::SplitPill => {
                // Kiri: ikon mikro + teks adaptif | Pembatas tipis | Kanan: jam aktual + mata hidup
                let clock_w = 38.0 * scale;
                let clock_rect = RectF::new(
                    eyes_rect.x - clock_w - 4.0 * scale,
                    rect.y,
                    clock_w,
                    rect.h,
                );
                let div_x = clock_rect.x - 6.0 * scale;
                let div_h = rect.h * 0.46;
                c.draw_line(
                    div_x,
                    rect.center_y() - div_h * 0.5,
                    div_x,
                    rect.center_y() + div_h * 0.5,
                    1.0,
                    p.text_muted.with_alpha(0.38 * alpha),
                );
                c.draw_text(
                    &state.live_clock,
                    clock_rect,
                    if is_thin { 11.2 } else { 12.2 } * scale,
                    TextWeight::Bold,
                    TextAlign::Center,
                    p.text_secondary.with_alpha(0.92 * alpha),
                );
                draw_right_companion_indicator(c, eyes_rect, speech, state, p, accent, alpha);

                let icon_r = RectF::new(
                    rect.x + pad_x,
                    rect.center_y() - icon_sz * 0.5,
                    icon_sz,
                    icon_sz,
                );
                draw_icon(c, icon_kind, icon_r, accent.with_alpha(alpha));
                let tx = icon_r.right() + 6.0 * scale;
                let tw = (div_x - tx - 6.0 * scale).max(24.0);
                c.draw_text(
                    &speech.text,
                    RectF::new(tx, rect.y, tw, rect.h),
                    font_sz,
                    TextWeight::SemiBold,
                    TextAlign::Left,
                    p.text_primary.with_alpha(alpha),
                );
            }
            NotifUiStyle::PulseDot => {
                // Zen ultra-minimalis: 1 titik aksen lembut + teks tenang + mata hidup
                let dot_cx = rect.x + pad_x + 4.0 * scale;
                let dot_cy = rect.center_y();
                c.fill_circle(dot_cx, dot_cy, 5.2 * scale, accent.with_alpha(0.22 * alpha));
                c.fill_circle(dot_cx, dot_cy, 2.8 * scale, accent.with_alpha(alpha));

                let line = match &speech.badge {
                    Some(b) => format!("{} · {b}", speech.text),
                    None => speech.text.clone(),
                };
                let tx = dot_cx + 9.0 * scale;
                let tw = (eyes_rect.x - tx - 6.0 * scale).max(24.0);
                c.draw_text(
                    &line,
                    RectF::new(tx, rect.y, tw, rect.h),
                    font_sz,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_primary.with_alpha(alpha),
                );
                draw_right_companion_indicator(c, eyes_rect, speech, state, p, accent, alpha);
            }
            NotifUiStyle::InlineMinimal | NotifUiStyle::SideWing => {
                // Default paling menyatu: ikon mikro + teks adaptif + label aplikasi/jam tipis + mata hidup
                let icon_r = RectF::new(
                    rect.x + pad_x,
                    rect.center_y() - icon_sz * 0.5,
                    icon_sz,
                    icon_sz,
                );
                draw_icon(c, icon_kind, icon_r, accent.with_alpha(alpha));

                let mut text_right = eyes_rect.x - 6.0 * scale;
                if let Some(badge) = &speech.badge {
                    let bw = ((badge.chars().count() as f32) * 6.4 + 6.0).clamp(34.0, 92.0) * scale;
                    let br = RectF::new(eyes_rect.x - bw - 5.0 * scale, rect.y, bw, rect.h);
                    c.draw_text(
                        badge,
                        br,
                        if is_thin { 10.5 } else { 11.2 } * scale,
                        TextWeight::SemiBold,
                        TextAlign::Right,
                        accent.with_alpha(0.92 * alpha),
                    );
                    text_right = br.x - 5.0 * scale;
                }

                let tx = icon_r.right() + 6.5 * scale;
                let tw = (text_right - tx).max(24.0);
                c.draw_text(
                    &speech.text,
                    RectF::new(tx, rect.y, tw, rect.h),
                    font_sz,
                    TextWeight::SemiBold,
                    TextAlign::Left,
                    p.text_primary.with_alpha(alpha),
                );
                draw_right_companion_indicator(c, eyes_rect, speech, state, p, accent, alpha);
            }
        }
    }

    // Rim cahaya tipis di tepi kapsul notifikasi sesudah isi OLED agar tepi menyala bersih
    if let Some(bloom_col) = edge_bloom {
        c.draw_notif_edge_bloom_rim(rect, radius, bloom_col, bloom_intensity, bloom_pulse);
    }

    IdleRenderBounds {
        primary: rect,
        secondary: None,
        extra: None,
        corner_radius: radius,
        concave_ear_radius: ear,
        is_anchored: true,
        bloom_pad: if edge_bloom.is_some() { 11.0 * scale } else { 0.0 },
    }
}

fn draw_right_companion_indicator(
    c: &Canvas<'_>,
    eyes_rect: RectF,
    speech: &CompanionSpeech,
    state: &ShellState,
    p: &ThemePalette,
    accent: Rgba,
    alpha: f32,
) {
    if speech.mood == CompanionMood::MusicNow {
        let eq = RectF::new(
            eyes_rect.center_x() - 8.5,
            eyes_rect.center_y() - 5.0,
            17.0,
            10.0,
        );
        draw_equalizer_bars(c, eq, state.beat_level.max(0.45), accent.with_alpha(alpha));
    } else {
        draw_companion_eyes(c, eyes_rect, state, p, Some(accent), alpha);
    }
}

fn mood_visuals(mood: CompanionMood, p: &ThemePalette) -> (Rgba, IconKind) {
    match mood {
        CompanionMood::Greeting => (Rgba::from_hex(0x64D2FF, 1.0), IconKind::Spark),
        CompanionMood::PrayerApproaching => (p.accent_amber, IconKind::Mosque),
        CompanionMood::PrayerNow => (p.accent_green, IconKind::Mosque),
        CompanionMood::TypingCare => (Rgba::from_hex(0xA78BFA, 1.0), IconKind::Eye),
        CompanionMood::ScrollCare => (Rgba::from_hex(0x64D2FF, 1.0), IconKind::Eye),
        CompanionMood::MusicNow => (p.accent_green, IconKind::Music),
        CompanionMood::Hydration => (Rgba::from_hex(0x32ADE6, 1.0), IconKind::Droplet),
        CompanionMood::EyeRest => (Rgba::from_hex(0x7D7AFF, 1.0), IconKind::Eye),
        CompanionMood::Pomodoro => (p.accent_amber, IconKind::Timer),
        CompanionMood::BatteryLow => (p.accent_red, IconKind::BatteryBolt),
        CompanionMood::WindowsNotif => (p.accent_blue, IconKind::Bell),
    }
}

/// Cangkang OLED dengan napas rim mikro sangat halus agar kapsul idle terasa hidup organik tanpa mengganggu fokus.
fn draw_capsule_shell_living(
    c: &Canvas<'_>,
    rect: RectF,
    radius: f32,
    state: &ShellState,
    p: &ThemePalette,
    is_anchored: bool,
) {
    draw_capsule_shell(c, rect, radius, p);
    if !is_anchored || !state.settings.show_idle_blink || state.settings.reduced_motion {
        return;
    }
    let breath = 0.5 + 0.5 * state.companion.breath_phase.sin();
    let rim_tint = match state.companion.activity {
        ActivityContext::Scrolling => Rgba::from_hex(0x64D2FF, 0.06 + 0.11 * breath),
        ActivityContext::IdleAway if state.companion.drowsy_level >= 0.45 => {
            Rgba::from_hex(0xA78BFA, 0.05 + 0.09 * breath)
        }
        ActivityContext::Typing => Rgba::from_hex(0xFFFFFF, 0.05 + 0.08 * breath),
        _ => Rgba::from_hex(0xFFFFFF, 0.04 + 0.10 * breath),
    };
    c.stroke_rounded_rect(rect, radius, 0.9, rim_tint);
}

fn draw_capsule_shell(c: &Canvas<'_>, rect: RectF, radius: f32, p: &ThemePalette) {
    c.fill_rounded_rect(
        RectF::new(rect.x, rect.y + 1.2, rect.w, rect.h + 0.6),
        radius,
        Rgba::from_hex(0x000000, 0.22),
    );
    c.fill_rounded_rect(rect, radius, p.shell_bg);
    if p.shell_border.a > 0.01 {
        c.stroke_rounded_rect(rect, radius, 0.85, p.shell_border);
    }
}

fn render_secondary_dual(c: &Canvas<'_>, sec: RectF, state: &ShellState, p: &ThemePalette) {
    let vinyl = RectF::new(sec.x + 10.0, sec.center_y() - 9.0, 18.0, 18.0);
    draw_icon(c, IconKind::Vinyl, vinyl, p.accent_green);
    draw_privacy_dots(
        c,
        RectF::new(
            vinyl.right() + 6.0,
            sec.y,
            (sec.right() - vinyl.right() - 14.0).max(24.0),
            sec.h,
        ),
        state,
        p,
    );
}

fn draw_slot(
    c: &Canvas<'_>,
    slot: IdleSlot,
    rect: RectF,
    state: &ShellState,
    p: &ThemePalette,
    font_size: f32,
    align: TextAlign,
) {
    match slot {
        IdleSlot::Battery => draw_battery_slot(c, rect, state, p),
        IdleSlot::Clock => {
            c.draw_text(
                &state.live_clock,
                rect,
                font_size,
                TextWeight::Bold,
                align,
                p.text_primary,
            );
        }
        IdleSlot::Weather => {
            let txt = format!("{}°C", state.weather_temp_c);
            c.draw_text(&txt, rect, font_size, TextWeight::SemiBold, align, p.text_primary);
        }
        IdleSlot::CpuRam => {
            let txt = format!("{}%/{}%", state.cpu_pct, state.ram_pct);
            c.draw_text(&txt, rect, font_size - 1.0, TextWeight::SemiBold, align, p.text_secondary);
        }
        IdleSlot::Tasks => {
            let txt = format!("{}★", state.streak_days);
            c.draw_text(&txt, rect, font_size - 0.5, TextWeight::SemiBold, align, p.accent_amber);
        }
        IdleSlot::Prayer => {
            c.draw_text(&state.next_prayer, rect, font_size - 1.5, TextWeight::Medium, align, p.text_secondary);
        }
        IdleSlot::Music => {
            let eq = RectF::new(rect.center_x() - 13.0, rect.center_y() - 7.0, 26.0, 14.0);
            draw_equalizer_bars(c, eq, state.beat_level, p.accent_green);
        }
        IdleSlot::Notifications => {
            if state.unread_notifications > 0 {
                let txt = format!("{}", state.unread_notifications);
                let pill = RectF::new(rect.right() - 24.0, rect.center_y() - 9.0, 22.0, 18.0);
                c.fill_rounded_rect(pill, 9.0, p.accent_blue.with_alpha(0.24));
                c.draw_text(&txt, pill, 10.5, TextWeight::Bold, TextAlign::Center, p.accent_blue);
            }
        }
        IdleSlot::PrivacyDots => {
            draw_privacy_dots(c, rect, state, p);
        }
        IdleSlot::None => {}
    }
}

fn draw_battery_slot(c: &Canvas<'_>, rect: RectF, state: &ShellState, p: &ThemePalette) {
    let ring_r = (rect.h * 0.22).clamp(5.8, 7.6);
    let cx = rect.x + ring_r + 1.0;
    let cy = rect.center_y();
    let frac = match state.settings.status_ring {
        StatusRingSource::Battery => f32::from(state.battery_pct) / 100.0,
        StatusRingSource::Water => (state.wellness.water_pct() as f32) / 100.0,
        StatusRingSource::Tasks => 0.75,
        StatusRingSource::Pomodoro => 0.5,
        StatusRingSource::None => 0.0,
    };
    let ring_color = if state.battery_pct <= 20 && !state.battery_charging {
        p.accent_red
    } else {
        p.accent_green
    };
    c.stroke_circle(cx, cy, ring_r, 1.7, ring_color.with_alpha(0.26));
    if frac > 0.01 {
        c.draw_arc_ring(cx, cy, ring_r, frac, 1.9, ring_color);
    }
    if state.battery_charging {
        draw_icon(
            c,
            IconKind::BatteryBolt,
            RectF::new(cx - 4.4, cy - 4.4, 8.8, 8.8),
            ring_color,
        );
    }
    let label = format!("{}%", state.battery_pct);
    let tx = cx + ring_r + 4.5;
    let text_rect = RectF::new(tx, rect.y, (rect.right() - tx).max(16.0), rect.h);
    c.draw_text(&label, text_rect, 11.5, TextWeight::SemiBold, TextAlign::Left, p.text_primary);
}

fn draw_privacy_dots(c: &Canvas<'_>, rect: RectF, state: &ShellState, p: &ThemePalette) {
    let mut rx = rect.right() - 2.0;
    if state.mic_active {
        c.fill_circle(rx - 3.2, rect.center_y(), 3.0, p.accent_amber);
        rx -= 9.5;
    }
    if state.cam_active {
        c.fill_circle(rx - 3.2, rect.center_y(), 3.0, p.accent_green);
        rx -= 9.5;
    }
    if state.music_playing {
        let eq_w = 18.0_f32.min((rx - rect.x).max(0.0));
        if eq_w >= 11.0 {
            let eq = RectF::new(rx - eq_w - 1.0, rect.center_y() - 5.5, eq_w, 11.0);
            draw_equalizer_bars(c, eq, state.beat_level, p.accent_green);
        }
    } else if state.settings.show_idle_blink {
        let eyes_w = 19.0_f32.min((rx - rect.x).max(14.0));
        let eyes_rect = RectF::new(rx - eyes_w, rect.y, eyes_w, rect.h);
        draw_companion_eyes(c, eyes_rect, state, p, None, 1.0);
    }
}

/// Menggambar sepasang mata Companion hidup & ekspresif
/// (Normal, Blink, LookLeft/Right, FocusDown, ScrollWatch, Wink, Surprised, Happy ^ ^, Pray, MusicGroove, Sleepy + z).
fn draw_companion_eyes(
    c: &Canvas<'_>,
    rect: RectF,
    state: &ShellState,
    p: &ThemePalette,
    tint: Option<Rgba>,
    alpha: f32,
) {
    let comp = &state.companion;
    let expr = comp.expression;
    let openness = comp.blink_openness.clamp(0.12, 1.0);
    let reduced = state.settings.reduced_motion;

    // Napas vertikal mikro + loncatan ceria saat bangun/wink/hover + eye-tracking kursor + reaksi scroll
    let breath_dy = if reduced {
        0.0
    } else {
        comp.breath_phase.sin() * 0.42
    };
    let bounce_dy = if reduced || comp.happy_bounce_ms == 0 {
        0.0
    } else {
        let frac = ((comp.happy_bounce_ms as f32) / 420.0).clamp(0.0, 1.0);
        -1.55 * (PI * frac).sin()
    };
    let expr_dx = match expr {
        EyeExpression::LookLeft => -1.5,
        EyeExpression::LookRight => 1.5,
        _ => 0.0,
    };
    let expr_dy = match expr {
        EyeExpression::FocusDown => 1.35,
        _ => 0.0,
    };
    let live_gaze_x = if matches!(expr, EyeExpression::LookLeft | EyeExpression::LookRight) {
        0.0
    } else {
        comp.gaze_x
    };
    let gaze_dx = (expr_dx + live_gaze_x).clamp(-2.3, 2.3);
    let gaze_dy = (expr_dy + comp.gaze_y + comp.scroll_kick_y + breath_dy + bounce_dy)
        .clamp(-2.1, 2.2);

    let cy = rect.center_y() + gaze_dy;
    let spacing = 7.0;
    let left_cx = rect.center_x() - spacing * 0.5 + gaze_dx;
    let right_cx = rect.center_x() + spacing * 0.5 + gaze_dx;

    let base_color = match expr {
        EyeExpression::Happy | EyeExpression::Wink => tint.unwrap_or(Rgba::from_hex(0x64D2FF, 1.0)),
        EyeExpression::Surprised => tint.unwrap_or(Rgba::from_hex(0xE6F7FF, 1.0)),
        EyeExpression::ScrollWatch => tint.unwrap_or(Rgba::from_hex(0xA8E6FF, 1.0)),
        EyeExpression::Pray => tint.unwrap_or(p.accent_green),
        EyeExpression::Hydrate => tint.unwrap_or(Rgba::from_hex(0x32ADE6, 1.0)),
        EyeExpression::MusicGroove => tint.unwrap_or(p.accent_green),
        _ => tint.unwrap_or(p.text_primary.with_alpha(0.86)),
    }
    .with_alpha(alpha);

    let is_thin = rect.h <= 26.0;
    match expr {
        EyeExpression::Happy => {
            let w = 2.3;
            let h = 2.3;
            for cx in [left_cx, right_cx] {
                c.draw_line(cx - w, cy + 0.9, cx, cy - h, 1.65, base_color);
                c.draw_line(cx, cy - h, cx + w, cy + 0.9, 1.65, base_color);
            }
        }
        EyeExpression::Wink => {
            // Mata kiri terbuka berkilau + mata kanan melengkung kedip senyum
            let ew: f32 = if is_thin { 2.9 } else { 3.3 };
            let eh: f32 = if is_thin { 5.8 } else { 7.0 };
            let r = (ew * 0.5).min(eh * 0.5);
            c.fill_rounded_rect(
                RectF::new(left_cx - ew * 0.5, cy - eh * 0.5, ew, eh),
                r,
                base_color,
            );
            c.fill_circle(
                left_cx - ew * 0.16,
                cy - eh * 0.24,
                0.75,
                Rgba::from_hex(0xFFFFFF, 0.94 * alpha),
            );
            let w = 2.3;
            let h = 2.1;
            c.draw_line(right_cx - w, cy + 0.8, right_cx, cy - h, 1.65, base_color);
            c.draw_line(right_cx, cy - h, right_cx + w, cy + 0.8, 1.65, base_color);
        }
        EyeExpression::Surprised => {
            // Mata membulat ceria saat baru bangun dari mengantuk
            let ew: f32 = if is_thin { 3.5 } else { 4.0 };
            let eh: f32 = if is_thin { 6.6 } else { 8.0 };
            let r = (ew * 0.5).min(eh * 0.5);
            for cx in [left_cx, right_cx] {
                c.fill_rounded_rect(
                    RectF::new(cx - ew * 0.5, cy - eh * 0.5, ew, eh),
                    r,
                    base_color,
                );
                c.fill_circle(
                    cx - ew * 0.18,
                    cy - eh * 0.22,
                    0.95,
                    Rgba::from_hex(0xFFFFFF, 0.96 * alpha),
                );
                c.fill_circle(
                    cx + ew * 0.16,
                    cy + eh * 0.22,
                    0.45,
                    Rgba::from_hex(0xFFFFFF, 0.72 * alpha),
                );
            }
        }
        EyeExpression::Sleepy => {
            let ew: f32 = 3.8;
            let eh: f32 = (2.1 * openness).max(1.4);
            for cx in [left_cx, right_cx] {
                c.fill_rounded_rect(
                    RectF::new(cx - ew * 0.5, cy - eh * 0.5 + 0.6, ew, eh),
                    eh * 0.5,
                    base_color.with_alpha(0.76 * alpha),
                );
                c.draw_line(
                    cx - ew * 0.52,
                    cy - 1.3,
                    cx + ew * 0.52,
                    cy - 1.3,
                    1.1,
                    p.text_muted.with_alpha(0.72 * alpha),
                );
            }
            // Partikel huruf "z" mikro lembut mengapung pelan saat mengantuk
            if comp.drowsy_level >= 0.45 && !reduced {
                let z_p = comp.sleep_z_phase.clamp(0.0, 1.0);
                let z_alpha = (PI * z_p).sin().clamp(0.0, 1.0) * 0.78 * alpha;
                if z_alpha > 0.05 {
                    let zx = right_cx + 1.8 + z_p * 1.4;
                    let zy = rect.y + 1.5 + (1.0 - z_p) * 3.8;
                    c.draw_text_top(
                        "z",
                        RectF::new(zx, zy, 8.0, 10.0),
                        7.4,
                        TextWeight::SemiBold,
                        TextAlign::Left,
                        Rgba::from_hex(0xC4B5FD, z_alpha),
                    );
                }
            }
        }
        EyeExpression::ScrollWatch => {
            // Mata sedikit memanjang/fokus mengikuti arah guliran scroll
            let ew: f32 = if is_thin { 3.1 } else { 3.5 };
            let max_h: f32 = if is_thin { 5.0 } else { 6.0 };
            let eh = (max_h * openness).max(1.6);
            let r = (ew * 0.5).min(eh * 0.5);
            let glint_shift_y = (comp.scroll_kick_y * 0.35).clamp(-0.9, 0.9);
            for cx in [left_cx, right_cx] {
                c.fill_rounded_rect(
                    RectF::new(cx - ew * 0.5, cy - eh * 0.5, ew, eh),
                    r,
                    base_color,
                );
                if openness > 0.5 {
                    c.fill_circle(
                        cx - ew * 0.14,
                        cy - eh * 0.18 + glint_shift_y,
                        0.75,
                        Rgba::from_hex(0xFFFFFF, 0.94 * alpha),
                    );
                }
            }
        }
        _ => {
            let ew: f32 = if is_thin { 2.8 } else { 3.2 };
            let max_h: f32 = if is_thin { 5.8 } else { 7.0 };
            let eh = (max_h * openness).max(1.5);
            let r = (ew * 0.5).min(eh * 0.5);
            for cx in [left_cx, right_cx] {
                c.fill_rounded_rect(
                    RectF::new(cx - ew * 0.5, cy - eh * 0.5, ew, eh),
                    r,
                    base_color,
                );
                if openness > 0.55 {
                    c.fill_circle(
                        cx - ew * 0.16,
                        cy - eh * 0.24,
                        0.7,
                        Rgba::from_hex(0xFFFFFF, 0.90 * alpha),
                    );
                }
            }
        }
    }
}

fn lerp_rect(a: RectF, b: RectF, t: f32) -> RectF {
    let t = t.clamp(0.0, 1.0);
    RectF::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.w + (b.w - a.w) * t,
        a.h + (b.h - a.h) * t,
    )
}

fn translate_idle(geo: IdleGeometry, dx: f32, dy: f32) -> IdleGeometry {
    IdleGeometry {
        primary: geo.primary.translate(dx, dy),
        secondary: geo.secondary.map(|r| r.translate(dx, dy)),
        corner_radius: geo.corner_radius,
        concave_ear_radius: geo.concave_ear_radius,
        slot_left: geo.slot_left.translate(dx, dy),
        slot_center: geo.slot_center.translate(dx, dy),
        slot_right: geo.slot_right.translate(dx, dy),
    }
}

fn scale_rect_centered(r: RectF, factor: f32, pin_top: bool) -> RectF {
    let nw = r.w * factor;
    let nh = r.h * factor;
    let nx = r.center_x() - nw * 0.5;
    let ny = if pin_top { r.y } else { r.center_y() - nh * 0.5 };
    RectF::new(nx, ny, nw, nh)
}

/// Menggambar Center-Stage `IdleEyes` khas Aya Notch (2 pil putih `#FAFAFA` `7x15 DIP`, jarak 22 DIP,
/// kedip kosinus 280 ms, lirik halus, dan setiap kunjungan ke-3 berubah jadi senyum lengkung `^ ^` + `"Hai!"`).
fn draw_aya_center_eyes(c: &Canvas<'_>, rect: RectF, ce: CenterEyesRender, scale_pct: u16) {
    let scale = (f32::from(scale_pct) / 100.0) * (rect.h / 34.0).clamp(0.68, 1.15);
    let alpha = ce.presence.clamp(0.0, 1.0);
    let white = Rgba::from_hex(0xFAFAFA, alpha);

    let shift_for_hai = if ce.show_smile_hai { -14.0 * scale * ce.smile_alpha } else { 0.0 };
    let gaze_dx = ce.gaze_x * 4.5 * scale;
    let center_x = rect.center_x() + shift_for_hai + gaze_dx;
    let center_y = rect.center_y() + ce.y_offset_dip * scale;
    let eye_gap = 22.0 * scale;
    let lx = center_x - eye_gap * 0.5;
    let rx = center_x + eye_gap * 0.5;

    if ce.show_smile_hai && ce.smile_alpha > 0.45 {
        // Lengkungan senyum `^ ^` (radius 6.2 DIP, garis tebal 3.2 DIP) + teks putih "Hai!" di kanan
        let r_arc = 5.8 * scale;
        let sw = (3.2 * scale).clamp(2.2, 4.0);
        let sa = (ce.smile_alpha * alpha).clamp(0.0, 1.0);
        let col = Rgba::from_hex(0xFAFAFA, sa);
        c.draw_smile_arc(lx, center_y, r_arc, sw, col);
        c.draw_smile_arc(rx, center_y, r_arc, sw, col);
        let tx = rx + r_arc + 7.0 * scale;
        c.draw_text(
            "Hai!",
            RectF::new(tx, rect.y + ce.y_offset_dip * scale * 0.5, 42.0 * scale, rect.h),
            (11.0 * scale).clamp(9.5, 13.5),
            TextWeight::Bold,
            TextAlign::Left,
            col,
        );
    } else {
        // Dua pil vertikal putih OLED 7 x 15 DIP
        let ew = 7.0 * scale;
        let eh = (15.0 * scale * ce.height_scale * ce.blink_openness).max(1.8 * scale);
        let rad = (eh * 0.5).min(3.5 * scale);
        for ex in [lx, rx] {
            c.fill_rounded_rect(
                RectF::new(ex - ew * 0.5, center_y - eh * 0.5, ew, eh),
                rad,
                white,
            );
        }
    }
}

/// Menggambar 10 partikel selebrasi hijau-putih saat pengguna menjatuhkan berkas ke Notch.
fn draw_drop_burst_particles(c: &Canvas<'_>, rect: RectF, state: &ShellState, p: &ThemePalette) {
    let Some(t) = state.tactile.drop_burst_progress() else {
        return;
    };
    let alpha = (1.0 - t).powf(1.4).clamp(0.0, 1.0);
    if alpha <= 0.02 {
        return;
    }
    let ease = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
    let cx = rect.center_x();
    let cy = rect.center_y();
    for pt_p in TactileCapsuleState::drop_particles() {
        let dist = pt_p.speed_dip * ease + (rect.w * 0.28 * pt_p.angle_rad.cos().abs());
        let px = cx + pt_p.angle_rad.cos() * dist;
        let py = (cy + pt_p.angle_rad.sin() * (pt_p.speed_dip * 0.72 * ease)).max(2.0);
        let col = if pt_p.green {
            p.accent_green.with_alpha(alpha)
        } else {
            Rgba::from_hex(0xFFFFFF, alpha * 0.92)
        };
        c.fill_circle(px, py, pt_p.radius * (1.0 - 0.35 * t), col);
    }
}
