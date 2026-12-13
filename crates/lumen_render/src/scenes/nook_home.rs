// [Diubah oleh Gemini - 2026-12-08] Render Beranda Kompak ala Aya Notch + Mode Nook Lebar 5-slot (grid 29 sel)

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use crate::widgets::{draw_card, draw_equalizer_bars, draw_progress_bar, HitMap};
use lumen_core::i18n::{t, TextKey};
use lumen_core::layout::{ExpandedGeometry, RectF};
use lumen_core::navigation::{ShellState, UiAction};
use lumen_core::settings::NookWidgetKind;
use lumen_core::theme::{Rgba, ThemePalette};

pub fn render_nook_home(
    c: &Canvas<'_>,
    geo: &ExpandedGeometry,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    if !geo.is_wide {
        render_compact_aya_home(c, geo.content, state, p, hits);
        return;
    }

    for (slot_cfg, &rect) in state.settings.nook_slots.iter().zip(geo.nook_slots.iter()) {
        draw_card(c, rect, 16.0, p, false);
        match slot_cfg.kind {
            NookWidgetKind::ClockOrbit => draw_clock_orbit_card(c, rect, state, p),
            NookWidgetKind::NowPlaying => draw_now_playing_card(c, rect, state, p, hits),
            NookWidgetKind::Weather => draw_weather_card(c, rect, state, p),
            NookWidgetKind::QuickActions => draw_quick_actions_card(c, rect, state, p, hits),
            NookWidgetKind::StreakPrayer => draw_streak_prayer_card(c, rect, state, p),
            NookWidgetKind::SystemTokens => draw_system_tokens_card(c, rect, state, p),
            NookWidgetKind::CalendarNext
            | NookWidgetKind::PomodoroMini
            | NookWidgetKind::WaterTracker
            | NookWidgetKind::FileShelfMini => {
                draw_generic_mini_card(c, rect, slot_cfg.kind, state, p);
            }
        }
    }
}

/// Beranda kompak ala pulau hitam Aya Notch (422x118 dip): Jam + Cuaca/Salat | Media mini | 2x2 Aksi Cepat.
fn render_compact_aya_home(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let gap = 8.0;
    let left_w = (area.w * 0.29).max(106.0);
    let right_w = (area.w * 0.26).max(98.0);
    let mid_w = (area.w - left_w - right_w - gap * 2.0).max(120.0);

    let left = RectF::new(area.x, area.y, left_w, area.h);
    let mid = RectF::new(left.right() + gap, area.y, mid_w, area.h);
    let right = RectF::new(mid.right() + gap, area.y, right_w, area.h);

    // Kiri: Jam besar bersih + Cuaca + Salat berikutnya (tanpa kotak berat agar lapang seperti Aya)
    c.draw_text_top(
        &state.live_clock,
        RectF::new(left.x + 2.0, left.y + 2.0, left.w - 4.0, 34.0),
        27.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    draw_icon(
        c,
        IconKind::SunCloud,
        RectF::new(left.x + 2.0, left.y + 42.0, 15.0, 15.0),
        p.text_primary,
    );
    c.draw_text_top(
        &format!("{}° · {}", state.weather_temp_c, state.weather_desc),
        RectF::new(left.x + 21.0, left.y + 42.0, left.w - 23.0, 16.0),
        10.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );

    // Pil kecil Salat berikutnya + Streak di bagian bawah kiri
    let prayer_pill = RectF::new(left.x, left.bottom() - 44.0, left.w, 20.0);
    c.fill_rounded_rect(prayer_pill, 10.0, p.accent_green.with_alpha(0.14));
    draw_icon(
        c,
        IconKind::Crescent,
        RectF::new(prayer_pill.x + 6.0, prayer_pill.center_y() - 5.0, 10.0, 10.0),
        p.accent_green,
    );
    c.draw_text(
        &state.next_prayer,
        RectF::new(prayer_pill.x + 19.0, prayer_pill.y, prayer_pill.w - 23.0, prayer_pill.h),
        10.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.accent_green,
    );

    let streak_pill = RectF::new(left.x, left.bottom() - 20.0, left.w, 18.0);
    draw_icon(
        c,
        IconKind::Flame,
        RectF::new(streak_pill.x + 4.0, streak_pill.center_y() - 5.5, 11.0, 11.0),
        p.accent_amber,
    );
    c.draw_text(
        &format!("{} hari · {}% air", state.streak_days, state.wellness.water_pct()),
        RectF::new(streak_pill.x + 18.0, streak_pill.y, streak_pill.w - 18.0, streak_pill.h),
        10.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_muted,
    );

    // Tengah: Kartu media datar #16171D ala Aya
    draw_card(c, mid, 16.0, p, false);
    let mi = mid.inset(10.0);
    let art_sz = 38.0;
    let art = RectF::new(mi.x, mi.y, art_sz, art_sz);
    let drew_art = state
        .media_art
        .as_ref()
        .is_some_and(|bmp| c.draw_bgra_bitmap(bmp, art, 10.0));
    if !drew_art {
        c.fill_rounded_rect(
            art,
            10.0,
            if state.music_playing {
                Rgba::from_hex(0x3E2B86, 1.0)
            } else {
                p.card_hover_bg
            },
        );
        draw_icon(c, IconKind::Music, art.inset(8.0), Rgba::from_hex(0xFFFFFF, 0.94));
    }

    let tx = art.right() + 9.0;
    let tw = (mi.right() - tx).max(32.0);
    c.draw_text_top(
        &state.music_title,
        RectF::new(tx, mi.y + 1.0, tw, 17.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &state.music_artist,
        RectF::new(tx, mi.y + 19.0, tw, 15.0),
        10.0,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );

    // Garis timeline putih tipis ala Aya Music
    let bar_y = mi.bottom() - 35.0;
    draw_progress_bar(
        c,
        RectF::new(mi.x, bar_y, mi.w, 3.0),
        state.music_progress,
        Rgba::from_hex(0xFFFFFF, 0.16),
        p.text_primary,
    );

    // Kontrol playback borderless bersih (Prev / Play-Pause / Next)
    let btn_y = mi.bottom() - 25.0;
    let btn_h = 24.0;
    let btn_w = ((mi.w - 12.0) / 3.0).max(24.0);
    let ctrls = [
        (IconKind::SkipBack, UiAction::MediaPrev, false),
        (
            if state.music_playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            UiAction::MediaTogglePlay,
            true,
        ),
        (IconKind::SkipForward, UiAction::MediaNext, false),
    ];
    for (i, (icon, act, is_main)) in ctrls.into_iter().enumerate() {
        let br = RectF::new(mi.x + (i as f32) * (btn_w + 6.0), btn_y, btn_w, btn_h);
        let hov = state.hovered_action == Some(act);
        if is_main || hov {
            c.fill_rounded_rect(
                br,
                12.0,
                if is_main {
                    p.text_primary.with_alpha(0.14)
                } else {
                    p.card_hover_bg
                },
            );
        }
        draw_icon(
            c,
            icon,
            RectF::new(br.center_x() - 6.0, br.center_y() - 6.0, 12.0, 12.0),
            if is_main || hov {
                p.text_primary
            } else {
                p.text_secondary
            },
        );
        hits.push(br, act);
    }

    // Kanan: 2x2 ubin cepat datar tanpa border berisik
    let qgap = 6.0;
    let qw = ((right.w - qgap) * 0.5).max(24.0);
    let qh = ((right.h - qgap) * 0.5).max(24.0);
    let lang = state.settings.language;
    let quick = [
        (IconKind::Camera, t(lang, TextKey::QuickMirror), UiAction::QuickActionMirror, p.accent_blue),
        (IconKind::Mic, t(lang, TextKey::QuickDictate), UiAction::QuickActionDictate, p.accent_red),
        (IconKind::Timer, t(lang, TextKey::QuickFocus), UiAction::QuickActionFocus, p.accent_amber),
        (IconKind::Folder, t(lang, TextKey::QuickShelf), UiAction::QuickActionShelf, p.accent_green),
    ];
    for (idx, (icon, label, act, accent)) in quick.into_iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let tile = RectF::new(
            right.x + col * (qw + qgap),
            right.y + row * (qh + qgap),
            qw,
            qh,
        );
        let hov = state.hovered_action == Some(act);
        draw_card(c, tile, 14.0, p, hov);
        draw_icon(
            c,
            icon,
            RectF::new(tile.center_x() - 7.5, tile.y + 10.0, 15.0, 15.0),
            if hov { p.text_primary } else { accent },
        );
        c.draw_text(
            label,
            RectF::new(tile.x + 2.0, tile.bottom() - 20.0, tile.w - 4.0, 16.0),
            9.5,
            TextWeight::Medium,
            TextAlign::Center,
            if hov { p.text_primary } else { p.text_secondary },
        );
        hits.push(tile, act);
    }
}

fn draw_clock_orbit_card(c: &Canvas<'_>, r: RectF, state: &ShellState, p: &ThemePalette) {
    let inner = r.inset(12.0);
    c.draw_text_top(
        &state.live_clock,
        RectF::new(inner.x, inner.y, inner.w, 34.0),
        26.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &state.live_date,
        RectF::new(inner.x, inner.y + 34.0, inner.w, 18.0),
        11.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );
    let arc_y = inner.bottom() - 26.0;
    c.draw_line(
        inner.x,
        arc_y + 12.0,
        inner.right(),
        arc_y + 12.0,
        1.0,
        Rgba::from_hex(0xFFFFFF, 0.10),
    );
    let day_frac = parse_clock_fraction(&state.live_clock);
    let moon_x = inner.x + (inner.w - 12.0).max(0.0) * day_frac + 6.0;
    c.fill_circle(moon_x, arc_y + 4.0, 5.5, p.accent_amber);
    c.draw_text_top(
        &format!(
            "{}% · {}",
            state.battery_pct,
            if state.battery_charging { "AC" } else { "BAT" }
        ),
        RectF::new(inner.x, inner.bottom() - 16.0, inner.w, 16.0),
        10.5,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.accent_green,
    );
}

fn draw_now_playing_card(
    c: &Canvas<'_>,
    r: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let inner = r.inset(12.0);
    let art = RectF::new(inner.x, inner.y + 2.0, 44.0, 44.0);
    c.fill_rounded_rect(art, 12.0, Rgba::from_hex(0x3E2B86, 1.0));
    draw_icon(c, IconKind::Music, art.inset(9.0), Rgba::from_hex(0xFFFFFF, 0.95));

    let tx = art.right() + 10.0;
    let tw = (inner.right() - tx).max(32.0);
    c.draw_text_top(
        &state.music_title,
        RectF::new(tx, inner.y + 2.0, tw, 18.0),
        13.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &state.music_artist,
        RectF::new(tx, inner.y + 21.0, tw, 15.0),
        10.5,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_secondary,
    );
    draw_equalizer_bars(
        c,
        RectF::new(tx, inner.y + 39.0, 26.0, 11.0),
        if state.music_playing {
            state.beat_level.max(0.45)
        } else {
            0.15
        },
        p.accent_green,
    );

    let prog_y = inner.bottom() - 38.0;
    draw_progress_bar(
        c,
        RectF::new(inner.x, prog_y, inner.w, 3.5),
        state.music_progress,
        Rgba::from_hex(0xFFFFFF, 0.16),
        p.text_primary,
    );

    let ctrl_y = inner.bottom() - 26.0;
    let btn_w = ((inner.w - 12.0) / 3.0).max(24.0);
    let buttons = [
        (IconKind::SkipBack, UiAction::MediaPrev, false),
        (
            if state.music_playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            UiAction::MediaTogglePlay,
            true,
        ),
        (IconKind::SkipForward, UiAction::MediaNext, false),
    ];
    for (i, (icon, act, primary)) in buttons.into_iter().enumerate() {
        let br = RectF::new(inner.x + (i as f32) * (btn_w + 6.0), ctrl_y, btn_w, 24.0);
        let hovered = state.hovered_action == Some(act);
        let active = primary || hovered;
        c.fill_rounded_rect(
            br,
            12.0,
            if primary {
                p.pill_active_bg
            } else if hovered {
                p.card_hover_bg
            } else {
                p.card_hover_bg.with_alpha(0.55)
            },
        );
        draw_icon(
            c,
            icon,
            RectF::new(br.center_x() - 6.0, br.center_y() - 6.0, 12.0, 12.0),
            if primary {
                p.pill_active_fg
            } else if active {
                p.text_primary
            } else {
                p.text_secondary
            },
        );
        hits.push(br, act);
    }
}

fn parse_clock_fraction(hhmm: &str) -> f32 {
    let mut parts = hhmm.split(':');
    let h = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(12);
    let m = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    ((h.min(23) * 60 + m.min(59)) as f32 / (24.0 * 60.0)).clamp(0.05, 0.95)
}

fn draw_weather_card(c: &Canvas<'_>, r: RectF, state: &ShellState, p: &ThemePalette) {
    let inner = r.inset(12.0);
    draw_icon(
        c,
        IconKind::SunCloud,
        RectF::new(inner.x, inner.y, 24.0, 24.0),
        p.text_primary,
    );
    c.draw_text_top(
        &format!("{}°", state.weather_temp_c),
        RectF::new(inner.x, inner.y + 28.0, inner.w, 32.0),
        24.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &state.weather_desc,
        RectF::new(inner.x, inner.y + 62.0, inner.w, 16.0),
        10.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        "Lokal · Siaga",
        RectF::new(inner.x, inner.bottom() - 16.0, inner.w, 15.0),
        9.5,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );
}

fn draw_quick_actions_card(
    c: &Canvas<'_>,
    r: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let inner = r.inset(8.0);
    let lang = state.settings.language;
    let gap = 6.0;
    let cw = ((inner.w - gap) * 0.5).max(20.0);
    let ch = ((inner.h - gap) * 0.5).max(20.0);

    let tiles = [
        (IconKind::Camera, t(lang, TextKey::QuickMirror), UiAction::QuickActionMirror),
        (IconKind::Mic, t(lang, TextKey::QuickDictate), UiAction::QuickActionDictate),
        (IconKind::Timer, t(lang, TextKey::QuickFocus), UiAction::QuickActionFocus),
        (IconKind::Folder, t(lang, TextKey::QuickShelf), UiAction::QuickActionShelf),
    ];

    for (idx, (icon, label, action)) in tiles.into_iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let tile = RectF::new(
            inner.x + col * (cw + gap),
            inner.y + row * (ch + gap),
            cw,
            ch,
        );
        let hov = state.hovered_action == Some(action);
        c.fill_rounded_rect(
            tile,
            10.0,
            if hov { p.accent_blue } else { p.card_hover_bg },
        );
        let fg = if hov {
            Rgba::from_hex(0xFFFFFF, 1.0)
        } else {
            p.text_primary
        };
        draw_icon(
            c,
            icon,
            RectF::new(tile.center_x() - 7.5, tile.y + 8.0, 15.0, 15.0),
            fg,
        );
        c.draw_text(
            label,
            RectF::new(tile.x + 2.0, tile.bottom() - 18.0, tile.w - 4.0, 15.0),
            9.5,
            TextWeight::SemiBold,
            TextAlign::Center,
            fg,
        );
        hits.push(tile, action);
    }
}

fn draw_streak_prayer_card(c: &Canvas<'_>, r: RectF, state: &ShellState, p: &ThemePalette) {
    let inner = r.inset(10.0);
    draw_icon(
        c,
        IconKind::Flame,
        RectF::new(inner.x, inner.y + 2.0, 16.0, 16.0),
        p.accent_amber,
    );
    c.draw_text_top(
        &format!("{}d", state.streak_days),
        RectF::new(inner.x + 20.0, inner.y, inner.w - 20.0, 20.0),
        15.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        "Hari Bersih",
        RectF::new(inner.x, inner.y + 24.0, inner.w, 15.0),
        9.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_muted,
    );
    c.draw_line(
        inner.x,
        inner.center_y(),
        inner.right(),
        inner.center_y(),
        1.0,
        Rgba::from_hex(0xFFFFFF, 0.08),
    );
    draw_icon(
        c,
        IconKind::Crescent,
        RectF::new(inner.x, inner.center_y() + 10.0, 15.0, 15.0),
        p.accent_green,
    );
    c.draw_text_top(
        "Adzan",
        RectF::new(inner.x + 19.0, inner.center_y() + 11.0, inner.w - 19.0, 14.0),
        9.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_muted,
    );
    c.draw_text_top(
        &state.next_prayer,
        RectF::new(inner.x, inner.bottom() - 18.0, inner.w, 16.0),
        10.5,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.accent_green,
    );
}

fn draw_system_tokens_card(c: &Canvas<'_>, r: RectF, state: &ShellState, p: &ThemePalette) {
    let inner = r.inset(10.0);
    draw_icon(c, IconKind::Cpu, RectF::new(inner.x, inner.y, 16.0, 16.0), p.accent_blue);
    c.draw_text_top(
        &format!("CPU {}%", state.cpu_pct),
        RectF::new(inner.x, inner.y + 22.0, inner.w, 18.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &format!("RAM {}%", state.ram_pct),
        RectF::new(inner.x, inner.y + 42.0, inner.w, 16.0),
        11.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        &format!("AI {}k", state.ai_tokens_today / 1000),
        RectF::new(inner.x, inner.bottom() - 16.0, inner.w, 15.0),
        10.5,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.accent_green,
    );
}

fn draw_generic_mini_card(
    c: &Canvas<'_>,
    r: RectF,
    kind: NookWidgetKind,
    _state: &ShellState,
    p: &ThemePalette,
) {
    let inner = r.inset(10.0);
    let label = format!("{kind:?}");
    c.draw_text(&label, inner, 11.0, TextWeight::SemiBold, TextAlign::Center, p.text_secondary);
}
