// [Diubah oleh Gemini - 2026-12-13] Panel Lirik Sinkron Pro + Halaman Berkas Pro (Rak Multi-File + Copy File/Drag-Out + Riwayat Copy Teks & File + Unduhan Live)

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use crate::scenes::nook_home::render_nook_home;
use crate::widgets::{
    draw_card, draw_colored_pill, draw_icon_button, draw_ios_toggle, draw_nav_icon_item,
    draw_progress_bar, HitMap,
};
use notch_core::aya_idle::ColorDetails;
use notch_core::calendar_id::{format_bytes_short, ClipboardItem};
use notch_core::finance::format_idr_compact;
use notch_core::guard::{now_ms, StrictMode};
use notch_core::i18n::page_label;
use notch_core::layout::{solve_expanded_geometry, ExpandedGeometry, RectF};
use notch_core::navigation::{InlineInputMode, LyricsLoadStatus, ShellState, UiAction};
use notch_core::notifications::{app_brand_color_for_context, NotifFilterTab};
use notch_core::prayer::format_hm;
use notch_core::screentime::format_duration_short;
use notch_core::settings::{AmbientSoundKind, NavBarStyle, NotchPage};
use notch_core::theme::{Rgba, ThemePalette};
use notch_core::wellness::PomodoroPhase;

/// Merender panel notch terbuka bergaya Aya Notch (pulau hitam membulat + bar status atas + panah `<`/`>` + nav bawah).
pub fn render_expanded(
    c: &Canvas<'_>,
    canvas_w: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> ExpandedGeometry {
    render_expanded_with_shell(c, canvas_w, state, p, hits, true)
}

/// Sama seperti `render_expanded`, namun opsi `draw_outer_shell = false` dipakai saat GPU Dynamic Island Morph
/// agar cangkang pulau hanya digambar satu kali oleh orkestrator transisi tanpa double-shell/flicker.
pub fn render_expanded_with_shell(
    c: &Canvas<'_>,
    canvas_w: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
    draw_outer_shell: bool,
) -> ExpandedGeometry {
    let geo = solve_expanded_geometry(canvas_w, &state.settings);

    if draw_outer_shell {
        // Bayangan mikro ketat & cangkang pulau hitam pekat membulat (radius 28 dip ala Aya)
        c.fill_rounded_rect(
            RectF::new(geo.shell.x, geo.shell.y + 1.5, geo.shell.w, geo.shell.h + 0.8),
            geo.corner_radius,
            Rgba::from_hex(0x000000, 0.22),
        );
        c.fill_rounded_rect(geo.shell, geo.corner_radius, p.shell_bg);
        if p.shell_border.a > 0.01 {
            c.stroke_rounded_rect(geo.shell, geo.corner_radius, 0.9, p.shell_border);
        }
    }

    // 1. Bar status atas: [Judul halaman] ... [Cincin Baterai + Tanggal + Jam] ... [Garis] [⤢] [⚙] [Badge]
    render_top_status_bar(c, &geo, state, p, hits);

    // 2. Panah paginasi kiri `<` dan kanan `>` di tepi luar area konten (0-overlap)
    draw_side_chevron(
        c,
        hits,
        geo.btn_prev,
        IconKind::ChevronLeft,
        state.hovered_action == Some(UiAction::PrevPage),
        UiAction::PrevPage,
        p,
    );
    draw_side_chevron(
        c,
        hits,
        geo.btn_next,
        IconKind::ChevronRight,
        state.hovered_action == Some(UiAction::NextPage),
        UiAction::NextPage,
        p,
    );

    // 3. Isi halaman aktif (atau Kartu Peringatan Focus Guard / Input Teks Inline bila aktif!)
    if state.guard_alert.is_some() {
        render_guard_alert_overlay(c, geo.content, state, p, hits);
    } else if state.inline_input.is_some() {
        render_inline_input_overlay(c, geo.content, state, p, hits);
    } else {
        match state.active_page {
            NotchPage::Home => render_nook_home(c, &geo, state, p, hits),
            NotchPage::Music => render_music_page(c, geo.content, state, p, hits),
            NotchPage::Focus => render_focus_page(c, geo.content, state, p, hits),
            NotchPage::Agenda => render_agenda_page(c, geo.content, state, p, hits),
            NotchPage::Worship => render_worship_page(c, geo.content, state, p, hits),
            NotchPage::Files => render_files_page(c, geo.content, state, p, hits),
            NotchPage::Tools => render_tools_page(c, geo.content, state, p, hits),
            NotchPage::System => render_system_page(c, geo.content, state, p, hits),
        }
    }

    // 4. Bar navigasi bawah: Ikon vektor (default ala Aya) atau Titik Paginasi minimal
    render_bottom_nav(c, &geo, state, p, hits);

    geo
}

fn render_top_status_bar(
    c: &Canvas<'_>,
    geo: &ExpandedGeometry,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let h = geo.header;
    let lang = state.settings.language;

    // Judul halaman kiri (bersih seperti Aya: Pomodoro, Air & Salat, Notifikasi, Pengingat)
    let title_w = 104.0_f32.min((geo.btn_hide_line.x - h.x) * 0.34).max(56.0);
    let page_title = if state.caps_lock_hud_ticks > 0 {
        if state.caps_lock_on {
            "CAPS LOCK ON"
        } else {
            "CAPS LOCK OFF"
        }
    } else {
        match state.active_page {
            NotchPage::Focus => "Pomodoro",
            NotchPage::Worship => "Air & Salat",
            NotchPage::Tools => "Notifikasi",
            other => page_label(lang, other),
        }
    };
    c.draw_text(
        page_title,
        RectF::new(h.x, h.y, title_w, h.h),
        12.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        if state.caps_lock_hud_ticks > 0 {
            if state.caps_lock_on { p.accent_amber } else { p.text_secondary }
        } else {
            p.text_primary
        },
    );

    // Tengah bar status: [cincin baterai hijau + petir]  Tanggal  Jam (identik dengan bar atas Aya)
    let status_left = h.x + title_w + 4.0;
    let status_right = geo.btn_hide_line.x - 6.0;
    let status_w = (status_right - status_left).max(90.0);
    let status_cx = (status_left + status_right) * 0.5;
    let status_str = if let Some(ref caller) = state.wa_incoming_caller {
        format!("WA: {}", truncate_label(caller, 18))
    } else {
        format!("{}   {}", state.live_date, state.live_clock)
    };

    // Cincin baterai hijau mini di sisi kiri teks tanggal+jam
    let est_text_w = (status_str.len() as f32 * 5.8).min(status_w - 22.0);
    let ring_r = 6.2;
    let ring_cx = (status_cx - est_text_w * 0.5 - ring_r - 5.0).max(status_left + ring_r);
    let ring_cy = h.center_y();
    let bat_color = if state.battery_pct <= 20 && !state.battery_charging {
        p.accent_red
    } else {
        p.accent_green
    };
    c.stroke_circle(ring_cx, ring_cy, ring_r, 1.5, bat_color.with_alpha(0.28));
    c.draw_arc_ring(
        ring_cx,
        ring_cy,
        ring_r,
        f32::from(state.battery_pct) / 100.0,
        1.7,
        bat_color,
    );
    if state.battery_charging {
        draw_icon(
            c,
            IconKind::BatteryBolt,
            RectF::new(ring_cx - 4.0, ring_cy - 4.0, 8.0, 8.0),
            bat_color,
        );
    }

    let text_x = ring_cx + ring_r + 6.0;
    let text_w = (status_right - text_x).max(40.0);
    c.draw_text(
        &status_str,
        RectF::new(text_x, h.y, text_w, h.h),
        11.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_primary,
    );

    // 4 tombol mini kanan atas: [Mode Garis 1-klik] [Nook Lebar ⤢] [Pengaturan ⚙] [Command Palette]
    let hide_icon = if state.settings.hidden_to_line {
        IconKind::ShowPill
    } else {
        IconKind::HideToLine
    };
    draw_icon_button(
        c,
        hits,
        geo.btn_hide_line,
        hide_icon,
        state.settings.hidden_to_line,
        state.hovered_action == Some(UiAction::ToggleHideToLine),
        UiAction::ToggleHideToLine,
        p,
    );
    draw_icon_button(
        c,
        hits,
        geo.btn_pin,
        IconKind::Expand,
        state.settings.nook_wide,
        state.hovered_action == Some(UiAction::ToggleNookWide),
        UiAction::ToggleNookWide,
        p,
    );
    draw_icon_button(
        c,
        hits,
        geo.btn_settings,
        IconKind::Settings,
        state.settings_open,
        state.hovered_action == Some(UiAction::OpenSettings),
        UiAction::OpenSettings,
        p,
    );

    // Lencana kanan-atas berkilau (Ctrl+K Command Palette) bergaya aksen sudut kanan Aya + hover halo
    let pal_ht = if state.hovered_action == Some(UiAction::OpenPalette) {
        hits.hover_factor(UiAction::OpenPalette).max(0.85)
    } else {
        hits.hover_factor(UiAction::OpenPalette)
    };
    let pal_hov = pal_ht > 0.01;
    let pal_r = if pal_hov {
        let gr = RectF::new(
            geo.btn_palette.x - 2.2 * pal_ht,
            geo.btn_palette.y - 2.2 * pal_ht,
            geo.btn_palette.w + 4.4 * pal_ht,
            geo.btn_palette.h + 4.4 * pal_ht,
        );
        c.fill_rounded_rect(gr, 8.0, p.accent_blue.with_alpha(0.28 * pal_ht));
        RectF::new(
            geo.btn_palette.x - 0.9 * pal_ht,
            geo.btn_palette.y - 0.9 * pal_ht,
            geo.btn_palette.w + 1.8 * pal_ht,
            geo.btn_palette.h + 1.8 * pal_ht,
        )
    } else {
        geo.btn_palette
    };
    let pal_bg = if state.palette_open || pal_hov {
        p.accent_blue
    } else {
        p.accent_blue.with_alpha(0.24)
    };
    let pal_fg = if state.palette_open || pal_hov {
        Rgba::from_hex(0xFFFFFF, 1.0)
    } else {
        p.accent_blue
    };
    c.fill_rounded_rect(pal_r, 6.5, pal_bg);
    if pal_hov {
        c.stroke_rounded_rect(pal_r, 6.5, 1.0, Rgba::from_hex(0xFFFFFF, 0.45 * pal_ht));
    }
    draw_icon(c, IconKind::Spark, pal_r.inset(4.0), pal_fg);
    hits.push(geo.btn_palette, UiAction::OpenPalette);
}

fn draw_side_chevron(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    icon: IconKind,
    hovered: bool,
    action: UiAction,
    p: &ThemePalette,
) {
    let ht = if hovered {
        hits.hover_factor(action).max(0.85)
    } else {
        hits.hover_factor(action)
    };
    let is_hov = ht > 0.01;
    let draw_r = if is_hov {
        let gr = RectF::new(
            rect.x - 2.0 * ht,
            rect.y - 2.0 * ht,
            rect.w + 4.0 * ht,
            rect.h + 4.0 * ht,
        );
        c.fill_rounded_rect(gr, gr.h * 0.5, Rgba::from_hex(0xFFFFFF, 0.10 * ht));
        RectF::new(
            rect.x - 0.9 * ht,
            rect.y - 0.9 * ht,
            rect.w + 1.8 * ht,
            rect.h + 1.8 * ht,
        )
    } else {
        rect
    };
    c.fill_rounded_rect(
        draw_r,
        draw_r.h * 0.5,
        if is_hov {
            p.card_hover_bg
        } else {
            p.card_bg.with_alpha(0.75)
        },
    );
    if is_hov {
        c.fill_rounded_rect(draw_r, draw_r.h * 0.5, Rgba::from_hex(0xFFFFFF, 0.12 * ht));
        c.stroke_rounded_rect(draw_r, draw_r.h * 0.5, 1.0, Rgba::from_hex(0xFFFFFF, 0.34 * ht));
    }
    draw_icon(
        c,
        icon,
        draw_r.inset(3.5),
        if is_hov { p.text_primary } else { p.text_muted },
    );
    hits.push(rect, action);
}

fn page_icon(page: NotchPage) -> IconKind {
    match page {
        NotchPage::Home => IconKind::Home,
        NotchPage::Music => IconKind::Music,
        NotchPage::Focus => IconKind::Timer,
        NotchPage::Agenda => IconKind::Calendar,
        NotchPage::Worship => IconKind::Droplet,
        NotchPage::Files => IconKind::Folder,
        NotchPage::Tools => IconKind::Bell,
        NotchPage::System => IconKind::Cpu,
    }
}

fn render_bottom_nav(
    c: &Canvas<'_>,
    geo: &ExpandedGeometry,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    match state.settings.nav_style {
        NavBarStyle::Icons => {
            for &(page, rect) in &geo.nav_tabs {
                let act = UiAction::SelectPage(page);
                draw_nav_icon_item(
                    c,
                    hits,
                    rect,
                    page_icon(page),
                    state.active_page == page,
                    state.hovered_action == Some(act),
                    act,
                    p,
                );
            }
        }
        NavBarStyle::Dots => {
            for &(page, rect) in &geo.nav_tabs {
                let act = UiAction::SelectPage(page);
                let active = state.active_page == page;
                let hovered = state.hovered_action == Some(act);
                if active {
                    let pill_w = (rect.w * 0.92).clamp(14.0, 22.0);
                    let pill = RectF::new(
                        rect.center_x() - pill_w * 0.5,
                        rect.center_y() - 2.2,
                        pill_w,
                        4.4,
                    );
                    c.fill_rounded_rect(pill, 2.2, p.text_primary);
                } else {
                    let r = if hovered { 3.0 } else { 2.2 };
                    c.fill_circle(
                        rect.center_x(),
                        rect.center_y(),
                        r,
                        if hovered {
                            p.text_secondary
                        } else {
                            p.text_muted.with_alpha(0.55)
                        },
                    );
                }
                hits.push(rect, act);
            }
        }
    }
}

/// Halaman Musik bergaya Aya (`aya-ref-pinned-page0.png`): cover besar membulat di kiri + judul/timeline putih/kontrol borderless di kanan (+ toggle Mixer WASAPI).
fn render_music_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let art_sz = area.h.min(114.0);
    let art = RectF::new(area.x, area.center_y() - art_sz * 0.5, art_sz, art_sz);

    // Cover album membulat besar (r = 20 dip): pakai sampul nyata GSMTC bila tersedia
    let drew_art = state
        .media_art
        .as_ref()
        .is_some_and(|bmp| c.draw_bgra_bitmap(bmp, art, 20.0));
    if !drew_art {
        let cover_bg = if state.music_playing {
            Rgba::from_hex(0x3B287E, 1.0)
        } else {
            Rgba::from_hex(0x28224A, 1.0)
        };
        c.fill_rounded_rect(art, 20.0, cover_bg);
        c.fill_rounded_rect(
            art.inset(1.0),
            19.0,
            Rgba::from_hex(0xFFFFFF, 0.04),
        );
        draw_icon(
            c,
            IconKind::Music,
            art.inset(art_sz * 0.24),
            Rgba::from_hex(0xF3F4F8, 0.95),
        );
    }
    c.stroke_rounded_rect(art, 20.0, 0.8, Rgba::from_hex(0xFFFFFF, 0.12));

    let rx = art.right() + 14.0;
    let rw = (area.right() - rx).max(120.0);

    if state.music_show_mixer {
        // Mode Mixer WASAPI per-app di dalam kartu kanan
        c.draw_text_top(
            "Mixer Audio Per-App",
            RectF::new(rx, area.y + 2.0, rw - 68.0, 18.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 62.0, area.y, 62.0, 20.0),
            "Pemutar",
            None,
            p.card_bg,
            p.accent_blue,
            UiAction::ToggleMusicMixer,
        );
        if state.audio_apps.is_empty() {
            c.draw_text_top(
                "Belum ada sesi audio aktif",
                RectF::new(rx, area.y + 36.0, rw, 18.0),
                11.0,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_secondary,
            );
        } else {
            for (idx, app) in state.audio_apps.iter().take(3).enumerate() {
                let row_y = area.y + 26.0 + (idx as f32) * 30.0;
                let mute_w = 46.0;
                let lw = (rw - mute_w - 8.0).max(50.0);
                let pct = (app.volume * 100.0).round() as u32;
                c.draw_text_top(
                    &format!("{} · {}%", truncate_label(&app.name, 14), pct),
                    RectF::new(rx, row_y, lw, 14.0),
                    10.5,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_primary,
                );
                draw_progress_bar(
                    c,
                    RectF::new(rx, row_y + 16.0, lw, 3.5),
                    if app.muted { 0.0 } else { app.volume },
                    Rgba::from_hex(0xFFFFFF, 0.14),
                    if app.muted { p.text_muted } else { p.accent_blue },
                );
                let act = UiAction::AudioToggleMute(idx);
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(area.right() - mute_w, row_y + 1.0, mute_w, 20.0),
                    if app.muted { "Bisu" } else { "Aktif" },
                    None,
                    if app.muted { p.accent_red.with_alpha(0.24) } else { p.card_bg },
                    if app.muted { p.accent_red } else { p.text_primary },
                    act,
                );
            }
        }
        return;
    }

    if state.music_show_lyrics {
        // Mode Lirik Sinkron 3-Baris Inline ala Aya Notch Pro + badge status, intro, & kontrol offset manual
        let (status_txt, status_col) = match state.lyrics_status {
            LyricsLoadStatus::Synced => ("Lirik · Sinkron", p.accent_green),
            LyricsLoadStatus::Plain => ("Lirik · Teks", p.accent_blue),
            LyricsLoadStatus::Loading => ("Lirik · Memuat…", p.text_secondary),
            LyricsLoadStatus::NotFound => ("Lirik · Kosong", p.accent_amber),
            LyricsLoadStatus::Idle => ("Lirik Otomatis", p.text_primary),
        };
        c.draw_text_top(
            status_txt,
            RectF::new(rx, area.y + 2.0, (rw - 180.0).max(52.0), 18.0),
            11.0,
            TextWeight::Bold,
            TextAlign::Left,
            status_col,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 176.0, area.y, 56.0, 20.0),
            "Di Idle",
            None,
            if state.settings.idle_lyrics_enabled { p.accent_green.with_alpha(0.28) } else { p.card_bg },
            if state.settings.idle_lyrics_enabled { p.accent_green } else { p.text_secondary },
            UiAction::ToggleIdleLyrics,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 116.0, area.y, 58.0, 20.0),
            if state.floating_lyrics_open { "Tutup" } else { "Melayang" },
            None,
            if state.floating_lyrics_open { p.accent_blue } else { p.card_bg },
            if state.floating_lyrics_open { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.accent_blue },
            UiAction::ToggleFloatingLyrics,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 54.0, area.y, 54.0, 20.0),
            "Pemutar",
            None,
            p.card_bg,
            p.text_secondary,
            UiAction::ToggleLyricsMode,
        );
        let (prev_l, cur_l, next_l) = state.current_lyric_window();
        if let Some(cur) = cur_l {
            if let Some(prev) = prev_l {
                c.draw_text_top(
                    &truncate_label(prev, 44),
                    RectF::new(rx, area.y + 24.0, rw, 15.0),
                    9.6,
                    TextWeight::Regular,
                    TextAlign::Left,
                    p.text_muted.with_alpha(0.75),
                );
            }
            c.draw_text_top(
                &truncate_label(cur, 46),
                RectF::new(rx, area.y + 40.0, rw, 22.0),
                12.4,
                TextWeight::Bold,
                TextAlign::Left,
                p.text_primary,
            );
            if let Some(next) = next_l {
                c.draw_text_top(
                    &truncate_label(next, 44),
                    RectF::new(rx, area.y + 64.0, rw, 15.0),
                    9.8,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_secondary.with_alpha(0.78),
                );
            }
        } else if let Some(upcoming) = next_l {
            c.draw_text_top(
                "♪ Intro musik…",
                RectF::new(rx, area.y + 32.0, rw, 20.0),
                11.6,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_green,
            );
            c.draw_text_top(
                &format!("Berikutnya: {}", truncate_label(upcoming, 36)),
                RectF::new(rx, area.y + 54.0, rw, 16.0),
                9.8,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary.with_alpha(0.84),
            );
        } else {
            let empty_msg = match state.lyrics_status {
                LyricsLoadStatus::Loading => "Mencari lirik sinkron dari LRCLIB…",
                LyricsLoadStatus::NotFound => "Lirik belum tersedia di LRCLIB. Tekan ↻ untuk coba ulang.",
                _ => "Putar lagu di Spotify / Browser untuk memuat lirik otomatis…",
            };
            c.draw_text_top(
                empty_msg,
                RectF::new(rx, area.y + 36.0, rw, 36.0),
                10.8,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
        }
        let footer_info = if state.lyrics_offset_ms != 0 {
            format!(
                "Sync {:+.1}s · Idle: {}",
                state.lyrics_offset_ms as f32 / 1000.0,
                if state.settings.idle_lyrics_enabled { "Aktif" } else { "Mati" }
            )
        } else {
            format!(
                "Idle: {} · Fokus: {}",
                if state.settings.idle_lyrics_enabled { "Aktif" } else { "Mati" },
                state.settings.ambient_sound.label_id()
            )
        };
        c.draw_text_top(
            &footer_info,
            RectF::new(rx, area.bottom() - 16.0, (rw - 106.0).max(60.0), 14.0),
            9.0,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
        let btn_y = area.bottom() - 19.0;
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 100.0, btn_y, 34.0, 18.0),
            "-0.5s",
            None,
            p.card_bg,
            p.text_secondary,
            UiAction::LyricsOffsetDelta(-500),
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 62.0, btn_y, 34.0, 18.0),
            "+0.5s",
            None,
            p.card_bg,
            p.text_secondary,
            UiAction::LyricsOffsetDelta(500),
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 24.0, btn_y, 24.0, 18.0),
            "↻",
            None,
            p.card_bg,
            p.accent_blue,
            UiAction::LyricsReload,
        );
        return;
    }

    // Judul lagu tebal + tombol aksi cepat [Lirik] [Fokus] [×] kanan atas
    let title_w = (rw - 118.0).max(70.0);
    c.draw_text_top(
        &state.music_title,
        RectF::new(rx, area.y + 2.0, title_w, 22.0),
        14.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(area.right() - 114.0, area.y + 2.0, 40.0, 18.0),
        "Lirik",
        None,
        p.card_bg,
        p.accent_blue,
        UiAction::ToggleLyricsMode,
    );
    let amb_on = state.settings.ambient_sound != AmbientSoundKind::Off;
    draw_colored_pill(
        c,
        hits,
        RectF::new(area.right() - 70.0, area.y + 2.0, 48.0, 18.0),
        if amb_on { state.settings.ambient_sound.label_id() } else { "Suara" },
        None,
        if amb_on { p.accent_green.with_alpha(0.24) } else { p.card_bg },
        if amb_on { p.accent_green } else { p.text_secondary },
        UiAction::CycleAmbientSound,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(area.right() - 18.0, area.y + 2.0, 18.0, 18.0),
        "×",
        None,
        p.card_bg,
        p.text_muted,
        UiAction::MediaDismissCurrent,
    );
    let sub = if state.music_source.is_empty() {
        state.music_artist.clone()
    } else {
        format!("{} · {}", state.music_artist, state.music_source)
    };
    c.draw_text_top(
        &sub,
        RectF::new(rx, area.y + 28.0, rw, 16.0),
        11.0,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );

    // Timeline sejajar ala Aya: 01:14  ━━━━●──────  -02:42
    let tl_y = area.y + 58.0;
    let pos_str = format_ms_mmss(state.music_position_ms);
    let rem_ms = state.music_duration_ms.saturating_sub(state.music_position_ms);
    let rem_str = if state.music_duration_ms > 0 {
        format!("-{}", format_ms_mmss(rem_ms))
    } else {
        "-00:00".to_string()
    };
    let time_w = 38.0;
    c.draw_text(
        &pos_str,
        RectF::new(rx, tl_y - 6.0, time_w, 16.0),
        10.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text(
        &rem_str,
        RectF::new(area.right() - time_w, tl_y - 6.0, time_w, 16.0),
        10.0,
        TextWeight::Medium,
        TextAlign::Right,
        p.text_secondary,
    );
    let bar_x = rx + time_w + 6.0;
    let bar_w = (rw - time_w * 2.0 - 12.0).max(36.0);
    draw_progress_bar(
        c,
        RectF::new(bar_x, tl_y, bar_w, 3.5),
        state.music_progress,
        Rgba::from_hex(0xFFFFFF, 0.20),
        p.text_primary,
    );
    let thumb_x = bar_x + bar_w * state.music_progress.clamp(0.0, 1.0);
    c.fill_circle(thumb_x, tl_y + 1.75, 4.0, p.text_primary);

    // Bar kontrol bawah borderless ala Aya: [Mixer]   [<<]  [▶/||]  [>>]   [Speaker + Volume]
    let ctrl_y = area.bottom() - 28.0;
    let ctrl_h = 26.0;
    let mixer_btn = RectF::new(rx, ctrl_y, 26.0, ctrl_h);
    let mix_hov = state.hovered_action == Some(UiAction::ToggleMusicMixer);
    if mix_hov {
        c.fill_rounded_rect(mixer_btn, 13.0, p.card_hover_bg);
    }
    draw_icon(
        c,
        IconKind::Sliders,
        mixer_btn.inset(6.0),
        if mix_hov { p.text_primary } else { p.text_secondary },
    );
    hits.push(mixer_btn, UiAction::ToggleMusicMixer);

    // Transport tengah
    let mid_cx = rx + rw * 0.44;
    let btn_prev = RectF::new(mid_cx - 46.0, ctrl_y, 26.0, ctrl_h);
    let btn_play = RectF::new(mid_cx - 14.0, ctrl_y, 28.0, ctrl_h);
    let btn_next = RectF::new(mid_cx + 20.0, ctrl_y, 26.0, ctrl_h);

    for (rect, icon, act, primary) in [
        (btn_prev, IconKind::SkipBack, UiAction::MediaPrev, false),
        (
            btn_play,
            if state.music_playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            UiAction::MediaTogglePlay,
            true,
        ),
        (btn_next, IconKind::SkipForward, UiAction::MediaNext, false),
    ] {
        let hov = state.hovered_action == Some(act);
        if hov {
            c.fill_rounded_rect(rect, 13.0, p.card_hover_bg);
        }
        draw_icon(
            c,
            icon,
            rect.inset(if primary { 5.0 } else { 6.5 }),
            if primary || hov {
                p.text_primary
            } else {
                p.text_secondary
            },
        );
        hits.push(rect, act);
    }

    // Speaker + slider volume putih bersih di kanan bawah (mencerminkan volume app aktif pertama)
    let vol_x = (btn_next.right() + 10.0).min(area.right() - 62.0);
    let vol_avail = area.right() - vol_x;
    if vol_avail >= 44.0 {
        draw_icon(
            c,
            IconKind::Speaker,
            RectF::new(vol_x, ctrl_y + 6.0, 14.0, 14.0),
            p.text_primary,
        );
        let slider_x = vol_x + 18.0;
        let slider_w = (area.right() - slider_x - 2.0).max(20.0);
        let vol_frac = state
            .audio_apps
            .first()
            .map(|a| if a.muted { 0.0 } else { a.volume })
            .unwrap_or(0.75);
        draw_progress_bar(
            c,
            RectF::new(slider_x, ctrl_y + 11.5, slider_w, 3.0),
            vol_frac,
            Rgba::from_hex(0xFFFFFF, 0.22),
            p.text_primary,
        );
        let vx = slider_x + slider_w * vol_frac.clamp(0.0, 1.0);
        c.fill_circle(vx, ctrl_y + 13.0, 3.8, p.text_primary);
    }
}

/// Kartu Input Teks Inline di dalam Notch (ketik langsung domain blokir, tugas, keuangan, atau prompt AI).
fn render_inline_input_overlay(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let Some(inp) = &state.inline_input else {
        return;
    };
    draw_card(c, area, 16.0, p, false);
    c.stroke_rounded_rect(area, 16.0, 1.1, p.accent_blue.with_alpha(0.55));
    let bi = area.inset(10.0);
    c.draw_text_top(
        inp.mode.title(),
        RectF::new(bi.x, bi.y, bi.w - 64.0, 18.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_blue,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(bi.right() - 56.0, bi.y - 1.0, 56.0, 20.0),
        "Batal",
        None,
        p.card_hover_bg,
        p.text_secondary,
        UiAction::CancelInlineInput,
    );

    let box_rect = RectF::new(bi.x, bi.y + 24.0, bi.w, 30.0);
    c.fill_rounded_rect(box_rect, 10.0, p.shell_bg.with_alpha(0.90));
    c.stroke_rounded_rect(box_rect, 10.0, 1.1, p.accent_blue);
    let shown = if inp.text.is_empty() {
        inp.mode.placeholder().to_string()
    } else if inp.mode == InlineInputMode::AiSetApiKey {
        format!("{}|", "•".repeat(inp.text.chars().count().min(28)))
    } else {
        format!("{}|", inp.text)
    };
    c.draw_text(
        &shown,
        RectF::new(box_rect.x + 10.0, box_rect.y, box_rect.w - 20.0, box_rect.h),
        11.5,
        TextWeight::Medium,
        TextAlign::Left,
        if inp.text.is_empty() { p.text_muted } else { p.text_primary },
    );

    c.draw_text_top(
        "Ketik langsung atau Ctrl+V · Tekan Enter untuk simpan, Esc untuk batal",
        RectF::new(bi.x, bi.bottom() - 20.0, (bi.w - 92.0).max(80.0), 16.0),
        9.2,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(bi.right() - 86.0, bi.bottom() - 24.0, 86.0, 24.0),
        "Simpan ↵",
        None,
        p.accent_blue,
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::SubmitInlineInput,
    );
}

/// Kartu Peringatan Focus Guard (muncul otomatis saat situs/kata kunci terlarang terdeteksi di browser).
fn render_guard_alert_overlay(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let Some(alert) = &state.guard_alert else {
        return;
    };
    draw_card(c, area, 16.0, p, false);
    c.stroke_rounded_rect(area, 16.0, 1.2, p.accent_red.with_alpha(0.70));
    let inner = area.inset(12.0);
    draw_icon(c, IconKind::Shield, RectF::new(inner.x, inner.y, 18.0, 18.0), p.accent_red);
    let head = if alert.auto_closed {
        format!("Tab Ditutup Otomatis · {}", alert.matched)
    } else {
        format!("Peringatan Focus Guard · {}", alert.matched)
    };
    c.draw_text_top(
        &head,
        RectF::new(inner.x + 24.0, inner.y, inner.w - 24.0, 18.0),
        12.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_red,
    );
    let q_line = format!(
        "\"{}\"",
        truncate_label(&state.daily_quote.text, 78)
    );
    c.draw_text_top(
        &q_line,
        RectF::new(inner.x, inner.y + 24.0, inner.w, 32.0),
        10.5,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_primary,
    );
    let sub = if state.guard_lock_remaining_secs > 0 {
        format!(
            "Mode Kunci aktif ({}d tersisa) · Tarik napas dalam, jaga streak {} hari!",
            state.guard_lock_remaining_secs, state.streak_days
        )
    } else {
        format!(
            "{} · Streak {} hari · Bertahan hari ini: {}",
            state.daily_quote.source, state.streak_days, state.guard.resisted_today
        )
    };
    c.draw_text_top(
        &sub,
        RectF::new(inner.x, inner.y + 58.0, inner.w, 16.0),
        9.8,
        TextWeight::Medium,
        TextAlign::Left,
        p.accent_amber,
    );

    let by = inner.bottom() - 24.0;
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x, by, 152.0, 24.0),
        "Saya Kembali Fokus",
        None,
        p.accent_green,
        Rgba::from_hex(0x000000, 1.0),
        UiAction::StreakResisted,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x + 160.0, by, 92.0, 24.0),
        "Ganti Kutipan",
        None,
        p.card_hover_bg,
        p.text_primary,
        UiAction::StreakNextQuote,
    );
    if state.guard_lock_remaining_secs == 0 {
        draw_colored_pill(
            c,
            hits,
            RectF::new(inner.right() - 62.0, by, 62.0, 24.0),
            "Tutup",
            None,
            p.card_bg,
            p.text_muted,
            UiAction::GuardDismissAlert,
        );
    }
}

/// Halaman Fokus bergaya Aya: 4 Sub-Tab (`Pomodoro` | `Streak` | `Guard` | `Layar`) dengan garis bawah amber.
fn render_focus_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let tabs = [("Pomodoro", 0usize), ("Streak", 1), ("Guard", 2), ("Layar", 3)];
    let mut tx = area.x;
    for (lbl, idx) in tabs {
        let tw = 64.0;
        let tr = RectF::new(tx, area.y, tw, 18.0);
        let active = state.focus_sub_tab == idx;
        let hov = state.hovered_action == Some(UiAction::SelectFocusSubTab(idx));
        c.draw_text(
            lbl,
            tr,
            10.8,
            if active { TextWeight::SemiBold } else { TextWeight::Medium },
            TextAlign::Center,
            if active {
                p.text_primary
            } else if hov {
                p.text_secondary
            } else {
                p.text_muted
            },
        );
        if active {
            c.fill_rounded_rect(
                RectF::new(tr.x + 8.0, tr.bottom() + 1.0, tr.w - 16.0, 2.0),
                1.0,
                p.accent_amber,
            );
        }
        hits.push(tr, UiAction::SelectFocusSubTab(idx));
        tx += tw + 5.0;
    }

    let body = RectF::new(area.x, area.y + 24.0, area.w, (area.h - 24.0).max(56.0));
    match state.focus_sub_tab {
        1 => render_focus_streak_subtab(c, body, state, p, hits),
        2 => render_focus_guard_subtab(c, body, state, p, hits),
        3 => render_focus_screentime_subtab(c, body, state, p),
        _ => render_focus_pomodoro_subtab(c, body, state, p, hits),
    }
}

fn render_focus_pomodoro_subtab(
    c: &Canvas<'_>,
    body: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let left_w = (body.w * 0.64).max(170.0);
    let right_x = body.x + left_w + 10.0;
    let right_w = (body.right() - right_x).max(96.0);

    // Kiri: Penggaris garis vertikal amber (ikonik Aya Pomodoro!) — 15 · 30 · 45 · 60
    let labels = [(15u32, 0.23_f32), (30, 0.48), (45, 0.73), (60, 0.98)];
    for (num, frac) in labels {
        let lx = body.x + left_w * frac - 12.0;
        c.draw_text(
            &num.to_string(),
            RectF::new(lx, body.y, 24.0, 12.0),
            9.5,
            TextWeight::SemiBold,
            TextAlign::Center,
            if num <= state.wellness.pomodoro_focus_mins {
                p.accent_amber
            } else {
                p.text_muted.with_alpha(0.60)
            },
        );
    }

    let dial_y = body.y + 14.0;
    let dial_h = 34.0;
    let ticks = 36usize;
    let step = left_w / (ticks as f32);
    let active_frac = (state.wellness.pomodoro_focus_mins.clamp(5, 60) as f32) / 60.0;
    let active_idx = ((active_frac * (ticks as f32)).round() as usize).clamp(1, ticks);

    for i in 0..ticks {
        let x = body.x + (i as f32) * step + step * 0.5;
        let is_major = i % 3 == 0;
        let h = if is_major { dial_h } else { dial_h * 0.62 };
        let y0 = dial_y + (dial_h - h) * 0.5;
        let lit = i < active_idx;
        let col = if lit {
            p.accent_amber
        } else {
            p.accent_amber.with_alpha(0.22)
        };
        c.fill_rounded_rect(RectF::new(x - 1.1, y0, 2.2, h), 1.1, col);
    }
    // Penunjuk segitiga/titik amber di bawah garis durasi aktif
    let marker_x = body.x + ((active_idx.saturating_sub(1)) as f32) * step + step * 0.5;
    c.fill_circle(marker_x, dial_y + dial_h + 5.0, 2.8, p.accent_amber);

    // 5 zona klik preset durasi (15 / 25 / 35 / 45 / 60 menit) non-overlapping sepanjang dial
    let presets = [15u32, 25, 35, 45, 60];
    let zone_w = left_w / (presets.len() as f32);
    for (idx, &mins) in presets.iter().enumerate() {
        let zr = RectF::new(body.x + (idx as f32) * zone_w + 1.0, dial_y, zone_w - 2.0, dial_h + 6.0);
        hits.push(zr, UiAction::SetPomodoroMinutes(mins));
    }

    // Metadata bawah kiri (Tugas fokus aktif atau Istirahat 5m · Sesi hari ini · Reset)
    let foot_y = body.bottom() - 22.0;
    let foot_txt = if let Some(ref task) = state.active_focus_task {
        format!("Tugas: {}", truncate_label(task, 24))
    } else {
        format!(
            "Istirahat 5m  ·  Sesi hari ini: {}",
            state.wellness.pomodoro_sessions_today
        )
    };
    c.draw_text(
        &foot_txt,
        RectF::new(body.x, foot_y, (left_w - 58.0).max(80.0), 20.0),
        10.0,
        TextWeight::Medium,
        TextAlign::Left,
        if state.active_focus_task.is_some() { p.accent_amber } else { p.text_muted },
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(body.x + left_w - 52.0, foot_y, 52.0, 20.0),
        "Reset",
        None,
        p.card_bg,
        p.text_secondary,
        UiAction::PomodoroReset,
    );

    // Kanan: Pil Mulai/Jeda warna amber hangat gelap + digit 25:00 amber besar
    let start_btn = RectF::new(right_x + 4.0, body.y + 2.0, (right_w - 8.0).max(76.0), 26.0);
    let running = state.wellness.pomodoro_running;
    let start_bg = if running {
        p.accent_amber
    } else {
        Rgba::from_hex(0x4E320D, 1.0)
    };
    let start_fg = if running {
        Rgba::from_hex(0x000000, 1.0)
    } else {
        p.accent_amber
    };
    draw_colored_pill(
        c,
        hits,
        start_btn,
        if running { "Jeda" } else { "Mulai" },
        None,
        start_bg,
        start_fg,
        UiAction::PomodoroToggle,
    );

    c.draw_text(
        &state.wellness.format_pomodoro_mmss(),
        RectF::new(right_x, start_btn.bottom() + 6.0, right_w, 34.0),
        27.0,
        TextWeight::Bold,
        TextAlign::Center,
        p.accent_amber,
    );
    let phase_lbl = match state.wellness.pomodoro_phase {
        PomodoroPhase::Focus => "Fokus",
        PomodoroPhase::Break => "Istirahat",
    };
    c.draw_text(
        phase_lbl,
        RectF::new(right_x, body.bottom() - 18.0, right_w, 16.0),
        10.5,
        TextWeight::Medium,
        TextAlign::Center,
        p.text_muted,
    );
}

fn render_focus_streak_subtab(
    c: &Canvas<'_>,
    body: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let left = RectF::new(body.x, body.y, body.w * 0.47, body.h);
    let right = RectF::new(left.right() + 8.0, body.y, body.w - left.w - 8.0, body.h);

    // Kiri: Tanaman tumbuh vektor bertahap + Hari Bersih + tombol Check-in / Napas / Relapse
    let plant_box = RectF::new(left.x, left.y + 2.0, 32.0, 44.0);
    draw_streak_plant(c, plant_box, state.streak_days, p);

    let tx = plant_box.right() + 8.0;
    let tw = (left.right() - tx).max(70.0);
    c.draw_text_top(
        &format!("{} Hari Bersih", state.streak_days),
        RectF::new(tx, left.y + 2.0, tw, 22.0),
        16.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_amber,
    );
    let stage = state.guard.plant_stage(now_ms());
    let unlocked = state
        .guard
        .unlocked_count()
        .max(state.wellness.streak_badges_unlocked() as usize);
    c.draw_text_top(
        &format!("{stage} · {unlocked}/15 · Rekor {}", state.guard.best_days.max(u64::from(state.streak_days))),
        RectF::new(tx, left.y + 26.0, tw, 15.0),
        9.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );

    let by = left.bottom() - 22.0;
    let w1 = (left.w * 0.48).max(72.0);
    let w2 = (left.w * 0.25).max(38.0);
    let w3 = (left.w - w1 - w2 - 8.0).max(34.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(left.x, by, w1, 22.0),
        "Check-in",
        None,
        Rgba::from_hex(0x4E320D, 1.0),
        p.accent_amber,
        UiAction::StreakCheckIn,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(left.x + w1 + 4.0, by, w2, 22.0),
        if state.breathing_active { "Stop" } else { "Napas" },
        None,
        if state.breathing_active { p.accent_blue } else { p.card_bg },
        if state.breathing_active { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
        UiAction::StreakToggleBreathing,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(left.x + w1 + w2 + 8.0, by, w3, 22.0),
        "Reset",
        None,
        p.card_bg,
        p.text_muted,
        UiAction::StreakRelapse,
    );

    // Kanan: Mode Napas 4-4-4-4 ATAU Grid 3x5 Lencana + Kutipan Harian (tanpa teks Arab!)
    draw_card(c, right, 14.0, p, false);
    let ri = right.inset(8.0);
    if state.breathing_active {
        let phase_lbl = match (state.breathing_phase_sec / 4) % 4 {
            0 => "Tarik napas pelan (4 detik)...",
            1 => "Tahan lembut (4 detik)...",
            2 => "Hembuskan perlahan (4 detik)...",
            _ => "Rileks sejenak (4 detik)...",
        };
        c.draw_text_top(
            "Latihan Napas 4-4-4-4",
            RectF::new(ri.x, ri.y + 4.0, ri.w, 16.0),
            11.0,
            TextWeight::Bold,
            TextAlign::Center,
            p.accent_blue,
        );
        c.draw_text_top(
            phase_lbl,
            RectF::new(ri.x, ri.y + 28.0, ri.w, 20.0),
            11.5,
            TextWeight::SemiBold,
            TextAlign::Center,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.center_x() - 62.0, ri.bottom() - 22.0, 124.0, 22.0),
            "Saya Kembali Fokus",
            None,
            p.accent_green,
            Rgba::from_hex(0x000000, 1.0),
            UiAction::StreakResisted,
        );
    } else {
        // Grid 3x5 lencana di atas + kutipan harian & tombol ganti di bawah
        let grid_h = 34.0;
        let cw = ri.w / 5.0;
        let ch = grid_h / 3.0;
        for idx in 0..15 {
            let col = (idx % 5) as f32;
            let row = (idx / 5) as f32;
            let cx = ri.x + col * cw + cw * 0.5;
            let cy = ri.y + row * ch + ch * 0.5;
            let col_dot = if idx < unlocked {
                p.accent_amber
            } else {
                Rgba::from_hex(0xFFFFFF, 0.14)
            };
            c.fill_circle(cx, cy, 3.6, col_dot);
        }
        let q_y = ri.y + grid_h + 4.0;
        c.draw_text_top(
            &truncate_label(&state.daily_quote.text, 56),
            RectF::new(ri.x, q_y, (ri.w - 24.0).max(60.0), 28.0),
            9.2,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_secondary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.right() - 20.0, q_y + 2.0, 20.0, 20.0),
            "↻",
            None,
            p.card_hover_bg,
            p.accent_amber,
            UiAction::StreakNextQuote,
        );
    }
}

/// Menggambar vektor tanaman tumbuh bertahap (Benih -> Tunas -> Daun -> Pohon -> Berbuah) murni Direct2D.
fn draw_streak_plant(c: &Canvas<'_>, r: RectF, days: u32, p: &ThemePalette) {
    let cx = r.center_x();
    let base_y = r.bottom() - 4.0;
    // Pot/tanah kecil
    c.fill_rounded_rect(
        RectF::new(cx - 10.0, base_y - 4.0, 20.0, 5.0),
        2.5,
        Rgba::from_hex(0x5A4332, 0.9),
    );
    match days {
        0..=2 => {
            c.fill_circle(cx, base_y - 7.0, 4.0, p.accent_amber);
        }
        3..=6 => {
            c.draw_line(cx, base_y - 4.0, cx, base_y - 18.0, 2.2, p.accent_green);
            c.fill_circle(cx - 5.0, base_y - 18.0, 4.0, p.accent_green);
            c.fill_circle(cx + 5.0, base_y - 20.0, 3.5, p.accent_green);
        }
        7..=14 => {
            c.draw_line(cx, base_y - 4.0, cx, base_y - 26.0, 2.5, p.accent_green);
            c.fill_circle(cx - 6.5, base_y - 18.0, 5.0, p.accent_green);
            c.fill_circle(cx + 6.5, base_y - 22.0, 5.0, p.accent_green);
            c.fill_circle(cx, base_y - 29.0, 5.5, p.accent_green);
        }
        _ => {
            c.draw_line(cx, base_y - 4.0, cx, base_y - 24.0, 3.2, Rgba::from_hex(0x8B5E3C, 1.0));
            c.fill_circle(cx - 6.0, base_y - 25.0, 7.0, p.accent_green);
            c.fill_circle(cx + 6.0, base_y - 25.0, 7.0, p.accent_green);
            c.fill_circle(cx, base_y - 32.0, 8.0, p.accent_green);
            if days >= 30 {
                // Buah emas pada pohon >= 30 hari
                c.fill_circle(cx - 4.0, base_y - 27.0, 2.2, p.accent_amber);
                c.fill_circle(cx + 5.0, base_y - 24.0, 2.2, p.accent_amber);
                c.fill_circle(cx, base_y - 33.0, 2.2, p.accent_amber);
            }
        }
    }
}

/// Sub-tab Focus Guard 3-Tingkat + Pemblokir Website + Cooldown 10 Menit (Fitur Unik MacBook Notch).
fn render_focus_guard_subtab(
    c: &Canvas<'_>,
    body: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let left_w = body.w * 0.58;
    let left = RectF::new(body.x, body.y, left_w, body.h);
    let right = RectF::new(left.right() + 8.0, body.y, body.w - left_w - 8.0, body.h);

    // Kiri: Status Guard + saklar iOS + 3 tombol tingkat ketat + info jumlah situs & hosts
    draw_card(c, left, 14.0, p, false);
    let li = left.inset(8.0);
    draw_icon(c, IconKind::Shield, RectF::new(li.x, li.y + 1.0, 14.0, 14.0), p.accent_green);
    c.draw_text(
        "Blokir Situs",
        RectF::new(li.x + 18.0, li.y, (li.w - 54.0).max(52.0), 16.0),
        11.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    draw_ios_toggle(
        c,
        hits,
        RectF::new(li.right() - 32.0, li.y, 32.0, 16.0),
        state.guard.blocker.enabled,
        UiAction::GuardToggleEnabled,
        p,
    );

    // 3 pil tingkat ketat: Peringatan | Tutup Tab | Kunci 45d
    let my = li.y + 22.0;
    let gap = 4.0;
    let mw = ((li.w - gap * 2.0) / 3.0).max(46.0);
    for (i, mode) in [StrictMode::Warn, StrictMode::ForceClose, StrictMode::Lock]
        .into_iter()
        .enumerate()
    {
        let r = RectF::new(li.x + (i as f32) * (mw + gap), my, mw, 20.0);
        let active = state.guard.blocker.strict_mode == mode;
        draw_colored_pill(
            c,
            hits,
            r,
            mode.label_id(),
            None,
            if active { p.accent_amber } else { p.shell_bg.with_alpha(0.65) },
            if active { Rgba::from_hex(0x000000, 1.0) } else { p.text_secondary },
            UiAction::GuardSetStrictMode(mode),
        );
    }

    let dom_count = state.guard.effective_domains().len();
    let kw_count = state.guard.effective_keywords().len();
    let hosts_txt = format!("{dom_count} dom · {kw_count} kata kunci");
    c.draw_text_top(
        &hosts_txt,
        RectF::new(li.x, li.bottom() - 15.0, (li.w - 64.0).max(70.0), 14.0),
        9.2,
        TextWeight::Medium,
        TextAlign::Left,
        if state.guard.blocker.enabled { p.accent_green } else { p.text_muted },
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(li.right() - 60.0, li.bottom() - 17.0, 60.0, 17.0),
        "Daftar",
        None,
        p.accent_blue.with_alpha(0.22),
        p.accent_blue,
        UiAction::OpenGuardSettings,
    );

    // Kanan: 2 tombol cepat [+ Domain] [+ Kata], [Pasang Hosts], dan Pending 10 Menit / Hapus Kustom
    draw_card(c, right, 14.0, p, false);
    let ri = right.inset(8.0);
    let half_w = ((ri.w - 4.0) * 0.5).max(52.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(ri.x, ri.y, half_w, 20.0),
        "+ Domain",
        None,
        p.accent_blue,
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::OpenInlineInput(InlineInputMode::GuardAddDomain),
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(ri.x + half_w + 4.0, ri.y, ri.w - half_w - 4.0, 20.0),
        "+ Kata",
        None,
        Rgba::from_hex(0xA78BFA, 1.0),
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::OpenInlineInput(InlineInputMode::GuardAddKeyword),
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(ri.x, ri.y + 24.0, ri.w, 20.0),
        if state.guard.blocker.helper_installed { "Sinkron Hosts" } else { "Pasang Hosts UAC" },
        None,
        p.card_hover_bg,
        p.text_primary,
        UiAction::GuardInstallHostsHelper,
    );
    if let Some(first_p) = state.guard.blocker.pending.first() {
        let rem_min = first_p
            .effective_at
            .saturating_sub(now_ms())
            .div_ceil(60_000);
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.x, ri.bottom() - 20.0, ri.w, 20.0),
            &format!("Batal Pending ({rem_min}m)"),
            None,
            p.accent_red.with_alpha(0.24),
            p.accent_red,
            UiAction::GuardCancelPending,
        );
    } else if let Some(custom_kw) = state.guard.blocker.keywords.first() {
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.x, ri.bottom() - 20.0, ri.w, 20.0),
            &format!("\"{}\" ×", truncate_label(custom_kw, 12)),
            None,
            Rgba::from_hex(0xA78BFA, 0.22),
            Rgba::from_hex(0xA78BFA, 1.0),
            UiAction::GuardRemoveCustomKeyword(0),
        );
    } else if let Some(custom_dom) = state.guard.blocker.domains.first() {
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.x, ri.bottom() - 20.0, ri.w, 20.0),
            &format!("{} ×", truncate_label(custom_dom, 14)),
            None,
            p.shell_bg.with_alpha(0.70),
            p.text_secondary,
            UiAction::GuardRemoveCustomDomain(0),
        );
    } else {
        c.draw_text_top(
            "Jeda turun 10 menit aktif",
            RectF::new(ri.x, ri.bottom() - 15.0, ri.w, 14.0),
            9.2,
            TextWeight::Regular,
            TextAlign::Center,
            p.text_muted,
        );
    }
}

/// Sub-tab Screen Time Harian Lokal (situs terblokir disaring penuh).
fn render_focus_screentime_subtab(
    c: &Canvas<'_>,
    body: RectF,
    state: &ShellState,
    p: &ThemePalette,
) {
    let gap = 8.0;
    let cw = (body.w - gap) * 0.5;
    let left = RectF::new(body.x, body.y, cw, body.h);
    let right = RectF::new(left.right() + gap, body.y, cw, body.h);

    draw_card(c, left, 14.0, p, false);
    let li = left.inset(9.0);
    let total_str = state
        .screen_time
        .as_ref()
        .map(|s| format_duration_short(s.total_sec))
        .unwrap_or_else(|| "0m".to_string());
    c.draw_text_top(
        &format!("Layar Hari Ini · {total_str}"),
        RectF::new(li.x, li.y, li.w, 16.0),
        11.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_blue,
    );
    if let Some(st) = &state.screen_time {
        for (i, app) in st.apps.iter().take(3).enumerate() {
            c.draw_text_top(
                &format!("{} · {}", truncate_label(&app.name, 14), format_duration_short(app.sec)),
                RectF::new(li.x, li.y + 20.0 + (i as f32) * 16.0, li.w, 15.0),
                10.0,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_primary,
            );
        }
    } else {
        c.draw_text_top(
            "Mengumpulkan aktivitas aktif...",
            RectF::new(li.x, li.y + 26.0, li.w, 16.0),
            10.0,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_secondary,
        );
    }

    draw_card(c, right, 14.0, p, false);
    let ri = right.inset(9.0);
    c.draw_text_top(
        "Situs Bersih Teratas",
        RectF::new(ri.x, ri.y, ri.w, 16.0),
        11.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_green,
    );
    if let Some(st) = &state.screen_time {
        if st.sites.is_empty() {
            c.draw_text_top(
                "Belum ada domain tercatat",
                RectF::new(ri.x, ri.y + 24.0, ri.w, 16.0),
                10.0,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_muted,
            );
        } else {
            for (i, site) in st.sites.iter().take(3).enumerate() {
                c.draw_text_top(
                    &format!("{} · {}", truncate_label(&site.domain, 15), format_duration_short(site.sec)),
                    RectF::new(ri.x, ri.y + 20.0 + (i as f32) * 16.0, ri.w, 15.0),
                    10.0,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_primary,
                );
            }
        }
    } else {
        c.draw_text_top(
            "Situs terblokir 0 jejak riwayat",
            RectF::new(ri.x, ri.y + 26.0, ri.w, 16.0),
            9.8,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
    }
}

/// Halaman Ibadah & Hidrasi bergaya Aya (`aya-ref-pinned-page2.png`): botol silinder biru di kiri + liter & `+250 ml` tengah + 5-waktu Salat Kemenag di kanan!
fn render_worship_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    // 1. Kiri: Silinder/botol air vertikal membulat ala Aya Water
    let bottle_w = 42.0;
    let bottle = RectF::new(area.x, area.y + 4.0, bottle_w, (area.h - 8.0).max(60.0));
    c.fill_rounded_rect(bottle, 14.0, p.card_bg);
    let fill_frac = (state.wellness.water_pct() as f32) / 100.0;
    if fill_frac > 0.02 {
        let fh = (bottle.h * fill_frac).clamp(14.0, bottle.h);
        let fill_rect = RectF::new(bottle.x, bottle.bottom() - fh, bottle.w, fh);
        c.fill_rounded_rect(fill_rect, 13.0, p.accent_blue);
    }

    // 2. Tengah: Angka liter besar + Target % + bar tipis + pil biru "+250 ml" + tombol bundar Mata 20-20-20
    let mid_x = bottle.right() + 12.0;
    let mid_w = (area.w * 0.36).clamp(132.0, 176.0);
    let liters = (state.wellness.water_ml_today as f32) / 1000.0;
    let goal_l = (state.wellness.water_goal_ml as f32) / 1000.0;
    let liters_str = if state.wellness.water_ml_today.is_multiple_of(1000) {
        format!("{:.0}", liters)
    } else {
        format!("{:.2}", liters)
    };
    c.draw_text_top(
        &liters_str,
        RectF::new(mid_x, area.y + 4.0, 56.0, 28.0),
        23.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &format!("L / {:.0} L", goal_l),
        RectF::new(mid_x + 56.0, area.y + 13.0, (mid_w - 56.0).max(48.0), 16.0),
        11.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_muted,
    );
    c.draw_text_top(
        &format!("Target: {}%", state.wellness.water_pct()),
        RectF::new(mid_x, area.y + 36.0, mid_w, 16.0),
        10.5,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.accent_blue,
    );
    draw_progress_bar(
        c,
        RectF::new(mid_x, area.y + 56.0, mid_w, 4.0),
        fill_frac,
        p.card_bg,
        p.accent_blue,
    );

    let btn_y = area.bottom() - 28.0;
    let add_w = (mid_w - 64.0).max(74.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(mid_x, btn_y, add_w, 26.0),
        "+250 ml",
        Some(IconKind::Droplet),
        p.accent_blue,
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::WaterAdd250,
    );
    let eye_btn = RectF::new(mid_x + add_w + 4.0, btn_y, 26.0, 26.0);
    draw_icon_button(
        c,
        hits,
        eye_btn,
        IconKind::Shield,
        state.wellness.eye20_enabled,
        state.hovered_action == Some(UiAction::Eye20Toggle),
        UiAction::Eye20Toggle,
        p,
    );
    let tone_btn = RectF::new(eye_btn.right() + 4.0, btn_y, 26.0, 26.0);
    draw_icon_button(
        c,
        hits,
        tone_btn,
        IconKind::Bell,
        false,
        state.hovered_action == Some(UiAction::PlayTestTone),
        UiAction::PlayTestTone,
        p,
    );

    // 3. Kanan: 5-Waktu Salat Kemenag Offline bergaya kapsul bersih + highlight hijau pada waktu berikutnya
    let rx = mid_x + mid_w + 12.0;
    let rw = (area.right() - rx).max(110.0);
    let right = RectF::new(rx, area.y + 4.0, rw, (area.h - 8.0).max(60.0));
    draw_card(c, right, 14.0, p, false);
    let ri = right.inset(8.0);

    let ps = state.prayer_schedule;
    let prayers = [
        ("Subuh", format_hm(ps.subuh_min)),
        ("Dzuhur", format_hm(ps.dzuhur_min)),
        ("Ashar", format_hm(ps.ashar_min)),
        ("Maghrib", format_hm(ps.maghrib_min)),
        ("Isya", format_hm(ps.isya_min)),
    ];
    let row_h = (ri.h / 5.0).max(15.0);
    for (idx, (name, hm)) in prayers.into_iter().enumerate() {
        let ry = ri.y + (idx as f32) * row_h;
        let is_next = state.next_prayer.starts_with(name);
        let row = RectF::new(ri.x, ry, ri.w, row_h - 1.0);
        if is_next {
            c.fill_rounded_rect(row, 6.0, p.accent_green.with_alpha(0.18));
        }
        c.draw_text(
            name,
            RectF::new(row.x + 6.0, row.y, row.w * 0.54, row.h),
            10.0,
            if is_next { TextWeight::Bold } else { TextWeight::Medium },
            TextAlign::Left,
            if is_next { p.accent_green } else { p.text_secondary },
        );
        c.draw_text(
            &hm,
            RectF::new(row.x + row.w * 0.54, row.y, row.w * 0.46 - 6.0, row.h),
            10.0,
            if is_next { TextWeight::Bold } else { TextWeight::SemiBold },
            TextAlign::Right,
            if is_next { p.accent_green } else { p.text_primary },
        );
    }
}

/// Halaman Agenda, Catatan Mini, Checklist To-Do, Sticky Note & Dikte bergaya Aya.
fn render_agenda_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let left_w = area.w * 0.46;
    let right_x = area.x + left_w + 10.0;
    let right_w = (area.right() - right_x).max(120.0);

    // Kiri: Cincin Progres Tugas ala Aya Pro + Tanggal + Info ICS
    let (done_tasks, total_tasks) = state
        .notes
        .active_note()
        .map(|n| {
            let tot = n.tasks.len();
            let done = n.tasks.iter().filter(|t| t.done).count();
            (done, tot)
        })
        .unwrap_or((0, 0));
    let ring_r = 18.0;
    let ring_cx = area.x + ring_r + 2.0;
    let ring_cy = area.y + 24.0;
    c.stroke_circle(ring_cx, ring_cy, ring_r, 3.0, p.accent_green.with_alpha(0.20));
    if total_tasks > 0 {
        let frac = (done_tasks as f32) / (total_tasks as f32);
        c.draw_arc_ring(ring_cx, ring_cy, ring_r, frac.max(0.04), 3.0, p.accent_green);
    }
    c.draw_text(
        &format!("{done_tasks}/{total_tasks}"),
        RectF::new(ring_cx - 16.0, ring_cy - 8.0, 32.0, 16.0),
        10.2,
        TextWeight::Bold,
        TextAlign::Center,
        p.text_primary,
    );

    let info_x = ring_cx + ring_r + 10.0;
    let info_w = (left_w - (info_x - area.x)).max(76.0);
    c.draw_text_top(
        &truncate_label(&state.next_holiday, 20),
        RectF::new(info_x, area.y + 3.0, info_w, 15.0),
        10.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_blue,
    );
    c.draw_text_top(
        &state.live_date,
        RectF::new(info_x, area.y + 19.0, info_w, 22.0),
        14.8,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    let next_ics = state.calendar_events.first();
    let sub_info = if let Some(ev) = next_ics {
        let hm = ev.time_hm.as_deref().unwrap_or("Sepanjang hari");
        format!("ICS {hm} · {}", truncate_label(&ev.summary, 18))
    } else {
        format!(
            "{} catatan · {} tugas aktif",
            state.notes.notes.len(),
            state.notes.pending_task_count()
        )
    };
    c.draw_text_top(
        &sub_info,
        RectF::new(area.x, area.y + 49.0, left_w, 15.0),
        9.6,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );

    let btn_y = area.bottom() - 24.0;
    let bw = ((left_w - 8.0) / 3.0).max(46.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(area.x, btn_y, bw, 24.0),
        "+ Tugas",
        None,
        p.accent_blue,
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::OpenInlineInput(InlineInputMode::NoteAddTask),
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(area.x + bw + 4.0, btn_y, bw, 24.0),
        "Dikte",
        None,
        p.accent_red.with_alpha(0.24),
        p.accent_red,
        UiAction::ToolDictationTrigger,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(area.x + (bw + 4.0) * 2.0, btn_y, bw, 24.0),
        ".ics",
        None,
        p.card_hover_bg,
        p.text_primary,
        UiAction::ImportIcsFromClipboard,
    );

    // Kanan: Kartu Catatan Aktif + Checklist To-Do klik-centang + tombol Sematan Sticky Note
    let card = RectF::new(right_x, area.y + 2.0, right_w, (area.h - 4.0).max(60.0));
    draw_card(c, card, 14.0, p, false);
    let ci = card.inset(9.0);
    if let Some(note) = state.notes.active_note() {
        c.draw_text_top(
            &truncate_label(&note.title, 16),
            RectF::new(ci.x, ci.y, (ci.w - 76.0).max(52.0), 16.0),
            11.0,
            TextWeight::Bold,
            TextAlign::Left,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ci.right() - 72.0, ci.y - 1.0, 48.0, 18.0),
            if note.pinned_sticky { "Pinned" } else { "Sticky" },
            None,
            if note.pinned_sticky { p.accent_amber } else { p.card_hover_bg },
            if note.pinned_sticky { Rgba::from_hex(0x000000, 1.0) } else { p.text_secondary },
            UiAction::NoteToggleSticky,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ci.right() - 20.0, ci.y - 1.0, 20.0, 18.0),
            "↻",
            None,
            p.card_hover_bg,
            p.text_secondary,
            UiAction::NoteCycleActive,
        );

        if !note.tasks.is_empty() {
            for (idx, task) in note.tasks.iter().take(3).enumerate() {
                let ry = ci.y + 22.0 + (idx as f32) * 19.0;
                let focus_w = if task.done { 0.0 } else { 42.0 };
                let row = RectF::new(ci.x, ry, (ci.w - focus_w - 4.0).max(56.0), 17.0);
                let mark = if task.done { "✓" } else { "○" };
                c.draw_text(
                    &format!("{mark} {}", truncate_label(&task.text, if task.done { 24 } else { 17 })),
                    row,
                    9.8,
                    if task.done { TextWeight::Regular } else { TextWeight::Medium },
                    TextAlign::Left,
                    if task.done { p.text_muted } else { p.text_primary },
                );
                hits.push(row, UiAction::NoteToggleTask(idx));
                if !task.done {
                    draw_colored_pill(
                        c,
                        hits,
                        RectF::new(ci.right() - 40.0, ry + 0.5, 40.0, 16.0),
                        "Fokus",
                        None,
                        p.accent_amber.with_alpha(0.22),
                        p.accent_amber,
                        UiAction::StartTaskFocus(idx),
                    );
                }
            }
        } else {
            c.draw_text_top(
                &truncate_label(&note.body, 72),
                RectF::new(ci.x, ci.y + 22.0, ci.w, ci.h - 26.0),
                10.0,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_secondary,
            );
        }
    }
}

/// Halaman Berkas: Drop Tray 3-Zona (Rak + Kompres ZIP + Konversi Offline) + Unduhan Live + Server LAN Transfer HP (QR Code Direct2D!).
fn render_files_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    if state.files_sub_tab == 1 {
        // Sub-tab Transfer File HP <-> PC via LAN + QR Code murni Direct2D
        let qr_box = RectF::new(area.x, area.y + 2.0, area.h - 4.0, area.h - 4.0);
        c.fill_rounded_rect(qr_box, 12.0, Rgba::from_hex(0xFFFFFF, 1.0));
        if let Some(qr) = &state.lan_qr {
            let pad = 7.0;
            let inner_sz = (qr_box.w - pad * 2.0).max(40.0);
            let cell = inner_sz / (qr.size as f32);
            let black = Rgba::from_hex(0x000000, 1.0);
            for y in 0..qr.size {
                for x in 0..qr.size {
                    if qr.get(x, y) {
                        c.fill_rounded_rect(
                            RectF::new(
                                qr_box.x + pad + (x as f32) * cell,
                                qr_box.y + pad + (y as f32) * cell,
                                cell + 0.15,
                                cell + 0.15,
                            ),
                            0.0,
                            black,
                        );
                    }
                }
            }
        }
        let rx = qr_box.right() + 12.0;
        let rw = (area.right() - rx).max(140.0);
        c.draw_text_top(
            "Transfer HP <-> PC (LAN QR)",
            RectF::new(rx, area.y + 2.0, (rw - 56.0).max(80.0), 18.0),
            12.0,
            TextWeight::Bold,
            TextAlign::Left,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 52.0, area.y + 1.0, 52.0, 19.0),
            "Rak",
            None,
            p.card_bg,
            p.accent_blue,
            UiAction::ToggleFilesSubTab,
        );
        let url_line = if state.lan_transfer_active && !state.lan_transfer_url.is_empty() {
            state.lan_transfer_url.clone()
        } else {
            "Klik Aktifkan lalu scan QR dari HP (Wi-Fi sama)".to_string()
        };
        c.draw_text_top(
            &truncate_label(&url_line, 44),
            RectF::new(rx, area.y + 24.0, rw, 16.0),
            9.8,
            TextWeight::Medium,
            TextAlign::Left,
            if state.lan_transfer_active { p.accent_green } else { p.text_secondary },
        );
        c.draw_text_top(
            &format!(
                "Masuk otomatis ke Rak File · {} diterima · 0 auto-exec",
                state.lan_received_count
            ),
            RectF::new(rx, area.y + 44.0, rw, 16.0),
            9.5,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(rx, area.bottom() - 26.0, rw.min(180.0), 24.0),
            if state.lan_transfer_active {
                "Matikan Server LAN"
            } else {
                "Aktifkan Server LAN"
            },
            None,
            if state.lan_transfer_active {
                p.accent_red.with_alpha(0.26)
            } else {
                p.accent_blue
            },
            if state.lan_transfer_active {
                p.accent_red
            } else {
                Rgba::from_hex(0xFFFFFF, 1.0)
            },
            UiAction::ToolToggleLanTransfer,
        );
        return;
    }

    let gap = 8.0;
    let cw = ((area.w - gap) * 0.5).max(120.0);
    let left = RectF::new(area.x, area.y + 2.0, cw, (area.h - 4.0).max(60.0));
    let right = RectF::new(left.right() + gap, area.y + 2.0, cw, left.h);

    // === KIRI: Rak File Multi-Item (Seret masuk, Drag-Out keluar, Salin CF_HDROP, +Clip, ZIP, Konversi, Hapus satuan) ===
    draw_card(c, left, 14.0, p, state.drop_tray_armed);
    if state.drop_tray_armed {
        c.stroke_rounded_rect(left, 14.0, 1.4, p.accent_blue);
    }
    let li = left.inset(7.5);
    draw_icon(c, IconKind::Folder, RectF::new(li.x, li.y + 1.0, 13.0, 13.0), p.accent_blue);
    c.draw_text_top(
        &if state.drop_tray_armed {
            "Lepas di Sini!".to_string()
        } else {
            format!("Rak ({})", state.shelf.items.len())
        },
        RectF::new(li.x + 16.0, li.y, (li.w - 92.0).max(48.0), 15.0),
        10.4,
        TextWeight::Bold,
        TextAlign::Left,
        if state.drop_tray_armed { p.accent_blue } else { p.text_primary },
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(li.right() - 74.0, li.y - 0.5, 34.0, 16.0),
        "+Clip",
        None,
        p.accent_blue.with_alpha(0.22),
        p.accent_blue,
        UiAction::ShelfAddFromClipboard,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(li.right() - 37.0, li.y - 0.5, 37.0, 16.0),
        "QR",
        None,
        if state.lan_transfer_active { p.accent_green.with_alpha(0.24) } else { p.card_hover_bg },
        if state.lan_transfer_active { p.accent_green } else { p.text_secondary },
        UiAction::ToggleFilesSubTab,
    );

    if !state.shelf.items.is_empty() {
        let per_page = 3usize;
        let total = state.shelf.items.len();
        let max_page = total.saturating_sub(1) / per_page;
        let page = state.shelf_page.min(max_page);
        let start = page * per_page;
        for (row_i, item) in state.shelf.items.iter().skip(start).take(per_page).enumerate() {
            let abs_idx = start + row_i;
            let ry = li.y + 19.0 + (row_i as f32) * 20.0;
            let row_rect = RectF::new(li.x, ry, (li.w - 40.0).max(60.0), 18.0);
            let open_act = UiAction::ShelfOpen(abs_idx);
            let row_hov = hits.is_hovered(open_act);
            c.fill_rounded_rect(
                row_rect,
                6.0,
                if row_hov {
                    p.accent_blue.with_alpha(0.18)
                } else {
                    p.shell_bg.with_alpha(0.45)
                },
            );
            let sz_txt = format_bytes_short(item.size_bytes);
            let sz_w = 34.0;
            c.draw_text(
                &truncate_label(&item.name, 16),
                RectF::new(row_rect.x + 5.0, ry, (row_rect.w - sz_w - 8.0).max(40.0), 18.0),
                9.2,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_primary,
            );
            c.draw_text(
                &sz_txt,
                RectF::new(row_rect.right() - sz_w - 3.0, ry, sz_w, 18.0),
                8.0,
                TextWeight::Regular,
                TextAlign::Right,
                p.text_muted,
            );
            hits.push(row_rect, open_act);

            draw_colored_pill(
                c,
                hits,
                RectF::new(li.right() - 38.0, ry + 1.0, 20.0, 16.0),
                "Cp",
                None,
                p.accent_green.with_alpha(0.22),
                p.accent_green,
                UiAction::ShelfCopyFile(abs_idx),
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(li.right() - 16.0, ry + 1.0, 16.0, 16.0),
                "×",
                None,
                p.card_hover_bg,
                p.text_muted,
                UiAction::ShelfRemove(abs_idx),
            );
        }

        let by = li.bottom() - 19.0;
        let mut bx = li.x;
        if total > per_page {
            draw_colored_pill(
                c,
                hits,
                RectF::new(bx, by, 16.0, 19.0),
                "<",
                None,
                p.card_hover_bg,
                if page > 0 { p.text_primary } else { p.text_muted },
                UiAction::ShelfPageDelta(-1),
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(bx + 18.0, by, 16.0, 19.0),
                ">",
                None,
                p.card_hover_bg,
                if page < max_page { p.text_primary } else { p.text_muted },
                UiAction::ShelfPageDelta(1),
            );
            bx += 37.0;
        }
        let rem_w = (li.right() - bx).max(112.0);
        let bw = ((rem_w - 9.0) / 4.0).max(26.0);
        draw_colored_pill(c, hits, RectF::new(bx, by, bw, 19.0), "Salin", None, p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::ShelfCopyAll);
        draw_colored_pill(c, hits, RectF::new(bx + bw + 3.0, by, bw, 19.0), "ZIP", None, p.card_hover_bg, p.accent_green, UiAction::ShelfCompressZip);
        draw_colored_pill(c, hits, RectF::new(bx + (bw + 3.0) * 2.0, by, bw, 19.0), "Konv", None, p.card_hover_bg, p.accent_amber, UiAction::ShelfConvertFirst);
        draw_colored_pill(c, hits, RectF::new(bx + (bw + 3.0) * 3.0, by, bw, 19.0), "×", None, p.card_hover_bg, p.text_muted, UiAction::ShelfClear);
    } else {
        c.draw_text_top(
            "Seret berkas ke kapsul",
            RectF::new(li.x, li.y + 24.0, li.w, 15.0),
            10.0,
            TextWeight::Medium,
            TextAlign::Left,
            p.text_secondary,
        );
        c.draw_text_top(
            "Drag-out · Copy · ZIP · PDF/JPG",
            RectF::new(li.x, li.y + 42.0, li.w, 14.0),
            8.8,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(li.x, li.bottom() - 20.0, li.w, 20.0),
            "+ Titip File dari Clipboard",
            None,
            p.accent_blue.with_alpha(0.24),
            p.accent_blue,
            UiAction::ShelfAddFromClipboard,
        );
    }

    // === KANAN: Riwayat Copy (Teks + File CF_HDROP) <-> Unduhan Live ===
    draw_card(c, right, 14.0, p, false);
    let ri = right.inset(7.5);
    let active_dl = state.downloads.iter().filter(|d| d.active).count();

    if state.files_right_tab == 1 {
        draw_icon(c, IconKind::ShowPill, RectF::new(ri.x, ri.y + 1.0, 13.0, 13.0), p.accent_green);
        c.draw_text_top(
            &format!("Unduhan ({})", state.downloads.len()),
            RectF::new(ri.x + 16.0, ri.y, (ri.w - 64.0).max(56.0), 15.0),
            10.4,
            TextWeight::Bold,
            TextAlign::Left,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.right() - 44.0, ri.y - 0.5, 44.0, 16.0),
            "Copy",
            None,
            p.accent_blue.with_alpha(0.22),
            p.accent_blue,
            UiAction::ToggleFilesRightTab,
        );

        if state.downloads.is_empty() {
            c.draw_text_top(
                "Pantau .crdownload / .part",
                RectF::new(ri.x, ri.y + 26.0, ri.w, 15.0),
                10.0,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
            c.draw_text_top(
                "100% lokal · tanpa unggah cloud",
                RectF::new(ri.x, ri.y + 44.0, ri.w, 14.0),
                8.8,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_muted,
            );
        } else {
            for (row_i, dl) in state.downloads.iter().take(3).enumerate() {
                let ry = ri.y + 19.0 + (row_i as f32) * 20.0;
                let row_rect = RectF::new(ri.x, ry, ri.w, 18.0);
                c.fill_rounded_rect(row_rect, 6.0, p.shell_bg.with_alpha(0.45));
                let dot_col = if dl.active { p.accent_green } else { p.text_muted };
                c.fill_circle(ri.x + 6.0, ry + 9.0, 2.5, dot_col);
                c.draw_text(
                    &truncate_label(&dl.name, 19),
                    RectF::new(ri.x + 12.0, ry, (ri.w - 48.0).max(50.0), 18.0),
                    9.0,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_primary,
                );
                c.draw_text(
                    &format_bytes_short(dl.size_bytes),
                    RectF::new(ri.right() - 36.0, ry, 34.0, 18.0),
                    8.0,
                    TextWeight::Regular,
                    TextAlign::Right,
                    p.text_muted,
                );
            }
        }
        let by = ri.bottom() - 19.0;
        c.draw_text(
            "Folder Downloads",
            RectF::new(ri.x, by, (ri.w - 58.0).max(50.0), 19.0),
            8.8,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.right() - 54.0, by, 54.0, 19.0),
            "Buka",
            None,
            p.card_hover_bg,
            p.text_primary,
            UiAction::OpenDownloadsFolder,
        );
    } else {
        c.draw_text_top(
            &format!("Copy ({})", state.clipboard.entries.len()),
            RectF::new(ri.x, ri.y, (ri.w - 64.0).max(56.0), 15.0),
            10.4,
            TextWeight::Bold,
            TextAlign::Left,
            p.text_primary,
        );
        let dl_lbl = if active_dl > 0 {
            format!("Und·{active_dl}")
        } else {
            "Unduh".to_string()
        };
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.right() - 62.0, ri.y - 0.5, 44.0, 16.0),
            &dl_lbl,
            None,
            if active_dl > 0 { p.accent_green.with_alpha(0.24) } else { p.card_hover_bg },
            if active_dl > 0 { p.accent_green } else { p.text_secondary },
            UiAction::ToggleFilesRightTab,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(ri.right() - 16.0, ri.y - 0.5, 16.0, 16.0),
            "×",
            None,
            p.card_hover_bg,
            p.text_muted,
            UiAction::ClipboardClear,
        );

        if state.clipboard.entries.is_empty() {
            c.draw_text_top(
                "Ctrl+C teks atau file",
                RectF::new(ri.x, ri.y + 24.0, ri.w, 15.0),
                10.0,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
            c.draw_text_top(
                "Sandi password manager diabaikan",
                RectF::new(ri.x, ri.y + 42.0, ri.w, 14.0),
                8.6,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_muted,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(ri.x, ri.bottom() - 20.0, ri.w, 20.0),
                "Baca Clipboard Saat Ini",
                None,
                p.card_hover_bg,
                p.text_primary,
                UiAction::ClipboardRefreshNow,
            );
        } else {
            let per_page = 3usize;
            let total = state.clipboard.entries.len();
            let max_page = total.saturating_sub(1) / per_page;
            let page = state.clipboard_page.min(max_page);
            let start = page * per_page;
            for (row_i, entry) in state
                .clipboard
                .entries
                .iter()
                .skip(start)
                .take(per_page)
                .enumerate()
            {
                let abs_idx = start + row_i;
                let ry = ri.y + 19.0 + (row_i as f32) * 20.0;
                let is_file = matches!(entry, ClipboardItem::Files(_));
                let copy_act = UiAction::ClipboardCopy(abs_idx);
                let row_w = if is_file {
                    (ri.w - 54.0).max(56.0)
                } else {
                    (ri.w - 20.0).max(70.0)
                };
                let row_rect = RectF::new(ri.x, ry, row_w, 18.0);
                let row_hov = hits.is_hovered(copy_act);
                c.fill_rounded_rect(
                    row_rect,
                    6.0,
                    if row_hov {
                        p.accent_blue.with_alpha(0.20)
                    } else {
                        p.shell_bg.with_alpha(0.45)
                    },
                );
                let badge = RectF::new(ri.x + 3.0, ry + 3.0, 12.0, 12.0);
                let badge_col = if is_file { p.accent_green } else { p.accent_blue };
                c.fill_rounded_rect(badge, 3.5, badge_col.with_alpha(0.24));
                c.draw_text(
                    if is_file { "F" } else { "T" },
                    badge,
                    7.8,
                    TextWeight::Bold,
                    TextAlign::Center,
                    badge_col,
                );
                let summary = entry.display_summary();
                let max_chars = if is_file { 15 } else { 22 };
                c.draw_text(
                    &truncate_label(&summary, max_chars),
                    RectF::new(ri.x + 18.0, ry, (row_w - 21.0).max(36.0), 18.0),
                    9.0,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_primary,
                );
                hits.push(row_rect, copy_act);

                if is_file {
                    draw_colored_pill(
                        c,
                        hits,
                        RectF::new(ri.right() - 52.0, ry + 1.0, 34.0, 16.0),
                        "+Rak",
                        None,
                        p.accent_blue.with_alpha(0.22),
                        p.accent_blue,
                        UiAction::ClipboardSendToShelf(abs_idx),
                    );
                }
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(ri.right() - 16.0, ry + 1.0, 16.0, 16.0),
                    "×",
                    None,
                    p.card_hover_bg,
                    p.text_muted,
                    UiAction::ClipboardRemove(abs_idx),
                );
            }

            let by = ri.bottom() - 19.0;
            if total > per_page {
                c.draw_text(
                    &format!("Klik=Salin · {}/{}", page + 1, max_page + 1),
                    RectF::new(ri.x, by, (ri.w - 42.0).max(50.0), 19.0),
                    8.5,
                    TextWeight::Regular,
                    TextAlign::Left,
                    p.text_muted,
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(ri.right() - 38.0, by, 18.0, 19.0),
                    "<",
                    None,
                    p.card_hover_bg,
                    if page > 0 { p.text_primary } else { p.text_muted },
                    UiAction::ClipboardPageDelta(-1),
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(ri.right() - 18.0, by, 18.0, 19.0),
                    ">",
                    None,
                    p.card_hover_bg,
                    if page < max_page { p.text_primary } else { p.text_muted },
                    UiAction::ClipboardPageDelta(1),
                );
            } else {
                c.draw_text(
                    "Klik baris = salin ulang",
                    RectF::new(ri.x, by, (ri.w - 46.0).max(50.0), 19.0),
                    8.5,
                    TextWeight::Regular,
                    TextAlign::Left,
                    p.text_muted,
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(ri.right() - 44.0, by, 44.0, 19.0),
                    "Segar",
                    None,
                    p.card_hover_bg,
                    p.text_secondary,
                    UiAction::ClipboardRefreshNow,
                );
            }
        }
    }
}

/// Halaman Notifikasi & Alat bergaya Aya: 5 pil filter biru (`Notif` | `Utilitas` | `Keuangan` | `AI` | `App`).
fn render_tools_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let filters = [
        ("Notif", 0usize),
        ("Utilitas", 1),
        ("Keuangan", 2),
        ("AI BYOK", 3),
        ("Launcher", 4),
    ];
    let gap = 5.0;
    let pw = ((area.w - gap * 4.0) / 5.0).clamp(48.0, 92.0);
    for (idx, (lbl, fid)) in filters.into_iter().enumerate() {
        let r = RectF::new(area.x + (idx as f32) * (pw + gap), area.y, pw, 20.0);
        let active = state.tools_filter == fid;
        let hov = state.hovered_action == Some(UiAction::SelectToolsFilter(fid));
        draw_colored_pill(
            c,
            hits,
            r,
            lbl,
            None,
            if active {
                p.accent_blue
            } else if hov {
                p.card_hover_bg
            } else {
                p.card_bg
            },
            if active {
                Rgba::from_hex(0xFFFFFF, 1.0)
            } else {
                p.text_secondary
            },
            UiAction::SelectToolsFilter(fid),
        );
    }

    let body_y = area.y + 25.0;
    let body_h = (area.bottom() - body_y).max(56.0);
    let body = RectF::new(area.x, body_y, area.w, body_h);

    match state.tools_filter {
        1 => {
            if state.inline_prompter_view {
                // Mode Inline Teleprompter langsung di dalam Notch ala Aya Notch Pro (#11–#14)!
                draw_card(c, body, 14.0, p, false);
                let bi = body.inset(8.0);
                let script_w = (bi.w - 118.0).max(120.0);
                let lines: Vec<&str> = state.prompter.script.lines().filter(|l| !l.trim().is_empty()).collect();
                let line_idx = ((state.prompter.scroll_px / 18.0) as usize).min(lines.len().saturating_sub(1));
                let l1 = lines.get(line_idx).copied().unwrap_or("# TEKS PEMBUKAAN NARASUMBER");
                let l2 = lines.get(line_idx + 1).copied().unwrap_or("Tempel naskah dari Clipboard atau klik Putar.");
                c.draw_text_top(
                    &format!("▶ {}", truncate_label(l1, 34)),
                    RectF::new(bi.x, bi.y + 4.0, script_w, 22.0),
                    13.0,
                    TextWeight::Bold,
                    TextAlign::Left,
                    p.text_primary,
                );
                c.draw_text_top(
                    &truncate_label(l2, 42),
                    RectF::new(bi.x, bi.y + 30.0, script_w, 20.0),
                    11.0,
                    TextWeight::Medium,
                    TextAlign::Left,
                    p.text_secondary,
                );

                // Kontrol kanan: Putar/Jeda + speed -/+ + Ulang + Melayang + Kembali
                let rx = bi.right() - 110.0;
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(rx, bi.y + 2.0, 52.0, 22.0),
                    if state.prompter.playing { "⏸" } else { "▶ Putar" },
                    None,
                    p.accent_amber,
                    Rgba::from_hex(0x000000, 1.0),
                    UiAction::PrompterTogglePlay,
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(rx + 56.0, bi.y + 2.0, 54.0, 22.0),
                    "‹ Alat",
                    None,
                    p.card_hover_bg,
                    p.text_secondary,
                    UiAction::ToggleInlinePrompter,
                );
                let spd = (state.prompter.speed_px_per_sec / 10.0).round().max(1.0) as u32;
                draw_colored_pill(c, hits, RectF::new(rx, bi.y + 28.0, 24.0, 19.0), "-", None, p.card_hover_bg, p.text_primary, UiAction::PrompterSpeedDelta(-1));
                c.draw_text(&format!("{spd}x"), RectF::new(rx + 25.0, bi.y + 28.0, 32.0, 19.0), 10.0, TextWeight::Bold, TextAlign::Center, p.text_primary);
                draw_colored_pill(c, hits, RectF::new(rx + 58.0, bi.y + 28.0, 24.0, 19.0), "+", None, p.card_hover_bg, p.text_primary, UiAction::PrompterSpeedDelta(1));
                draw_colored_pill(c, hits, RectF::new(rx + 85.0, bi.y + 28.0, 25.0, 19.0), "↺", None, p.card_hover_bg, p.text_secondary, UiAction::PrompterReset);

                let by = bi.bottom() - 19.0;
                draw_colored_pill(c, hits, RectF::new(bi.x, by, 72.0, 19.0), "Dari Clip", None, p.card_hover_bg, p.text_primary, UiAction::PrompterLoadClipboard);
                draw_colored_pill(c, hits, RectF::new(bi.x + 78.0, by, 78.0, 19.0), if state.prompter.open { "Tutup Pop" } else { "Melayang" }, None, p.accent_blue.with_alpha(0.24), p.accent_blue, UiAction::ToolTogglePrompter);
            } else {
                // Utilitas Pro: 4 ubin kompak di atas + Strip Color Picker Pro (HEX/RGB/HSL/WCAG Aa + 5 warna terakhir) di bawah!
                let ug = 5.0;
                let color_bar_h = 26.0;
                let tiles_h = (body.h - color_bar_h - 5.0).max(46.0);
                let uw = ((body.w - ug * 3.0) / 4.0).max(66.0);
                let memo_title = if state.voice_memo_recording {
                    format!("● {:02}:{:02}", state.voice_memo_secs / 60, state.voice_memo_secs % 60)
                } else {
                    "Memo Suara".to_string()
                };
                let tiles = [
                    ("Snip+OCR", "Tarik Area", IconKind::Spark, UiAction::ToolScreenSnipOcr, p.accent_blue),
                    (&state.last_picked_color_hex, "Ulangi Loupe", IconKind::Droplet, UiAction::ToolColorPicker, p.accent_amber),
                    (&memo_title, if state.voice_memo_recording { "Stop .WAV" } else { "Rekam .WAV" }, IconKind::Mic, UiAction::ToggleVoiceMemo, p.accent_red),
                    ("Prompter", "Inline / Pop", IconKind::Sliders, UiAction::ToggleInlinePrompter, p.accent_green),
                ];
                for (i, (title, sub, icon, act, accent)) in tiles.into_iter().enumerate() {
                    let r = RectF::new(body.x + (i as f32) * (uw + ug), body.y, uw, tiles_h);
                    let hov = state.hovered_action == Some(act);
                    draw_card(c, r, 12.0, p, hov);
                    draw_icon(c, icon, RectF::new(r.x + 8.0, r.y + 8.0, 15.0, 15.0), accent);
                    c.draw_text_top(
                        title,
                        RectF::new(r.x + 27.0, r.y + 8.0, (r.w - 32.0).max(34.0), 15.0),
                        10.0,
                        TextWeight::Bold,
                        TextAlign::Left,
                        p.text_primary,
                    );
                    c.draw_text_top(
                        sub,
                        RectF::new(r.x + 8.0, r.bottom() - 16.0, r.w - 14.0, 13.0),
                        8.8,
                        TextWeight::Regular,
                        TextAlign::Left,
                        p.text_muted,
                    );
                    hits.push(r, act);
                }

                // Strip Color Picker Pro ala #30: Swatch + RGB + HSL + WCAG Aa + Riwayat Terakhir
                let cb = RectF::new(body.x, body.y + tiles_h + 5.0, body.w, color_bar_h);
                draw_card(c, cb, 10.0, p, false);
                let details = ColorDetails::from_hex(&state.last_picked_color_hex);
                let sw_col = details.as_ref().map_or(p.accent_blue, |d| {
                    Rgba {
                        r: f32::from(d.r) / 255.0,
                        g: f32::from(d.g) / 255.0,
                        b: f32::from(d.b) / 255.0,
                        a: 1.0,
                    }
                });
                let sw_r = RectF::new(cb.x + 6.0, cb.center_y() - 8.0, 16.0, 16.0);
                c.fill_rounded_rect(sw_r, 4.0, sw_col);
                c.stroke_rounded_rect(sw_r, 4.0, 0.8, Rgba::from_hex(0xFFFFFF, 0.35));

                let meta_txt = if let Some(ref d) = details {
                    format!("{} · {} · Aa {:.1}", d.hex, d.rgb_str, d.best_contrast)
                } else {
                    state.last_picked_color_hex.clone()
                };
                c.draw_text(
                    &meta_txt,
                    RectF::new(sw_r.right() + 7.0, cb.y, (cb.w - 134.0).max(110.0), cb.h),
                    9.4,
                    TextWeight::SemiBold,
                    TextAlign::Left,
                    p.text_primary,
                );

                // 5 swatch riwayat warna terakhir di kanan
                let mut sx = cb.right() - 8.0;
                for (idx, hex) in state.recent_picked_colors.iter().take(5).enumerate().rev() {
                    sx -= 16.0;
                    let sr = RectF::new(sx, cb.center_y() - 6.5, 13.0, 13.0);
                    let col = ColorDetails::from_hex(hex).map_or(p.card_hover_bg, |d| Rgba {
                        r: f32::from(d.r) / 255.0,
                        g: f32::from(d.g) / 255.0,
                        b: f32::from(d.b) / 255.0,
                        a: 1.0,
                    });
                    c.fill_rounded_rect(sr, 4.0, col);
                    c.stroke_rounded_rect(sr, 4.0, 0.7, Rgba::from_hex(0xFFFFFF, 0.25));
                    hits.push(sr, UiAction::SelectRecentColor(idx));
                    sx -= 3.0;
                }
            }
        }
        2 => {
            // Keuangan Lokal Offline + Input Cepat + Konverter Kurs (pengganti clean-room Ayasa Finance)
            let gw = (body.w - 8.0) * 0.5;
            let left = RectF::new(body.x, body.y, gw, body.h);
            let right = RectF::new(left.right() + 8.0, body.y, gw, body.h);
            draw_card(c, left, 14.0, p, false);
            let li = left.inset(8.0);
            c.draw_text_top("Keuangan Lokal", RectF::new(li.x, li.y, li.w - 50.0, 15.0), 10.5, TextWeight::Bold, TextAlign::Left, p.text_secondary);
            draw_colored_pill(c, hits, RectF::new(li.right() - 48.0, li.y - 1.0, 48.0, 16.0), "+ Catat", None, p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::OpenInlineInput(InlineInputMode::FinanceAddEntry));
            c.draw_text_top(&format_idr_compact(state.finance.balance_idr()), RectF::new(li.x, li.y + 19.0, li.w, 22.0), 15.5, TextWeight::Bold, TextAlign::Left, p.accent_green);
            let bw = (li.w - 6.0) * 0.5;
            draw_colored_pill(c, hits, RectF::new(li.x, li.bottom() - 22.0, bw, 22.0), "-50rb", None, p.accent_red.with_alpha(0.24), p.accent_red, UiAction::FinanceAddExpense50k);
            draw_colored_pill(c, hits, RectF::new(li.x + bw + 6.0, li.bottom() - 22.0, bw, 22.0), "+100rb", None, p.accent_green.with_alpha(0.24), p.accent_green, UiAction::FinanceAddIncome100k);

            draw_card(c, right, 14.0, p, false);
            let ri = right.inset(8.0);
            let cur = state.finance.selected_currency();
            let conv = state.finance.convert(1.0, "USD", cur);
            c.draw_text_top(&format!("Kurs 1 USD -> {cur}"), RectF::new(ri.x, ri.y, ri.w, 15.0), 10.5, TextWeight::Bold, TextAlign::Left, p.text_secondary);
            c.draw_text_top(&format!("{conv:.2} {cur}"), RectF::new(ri.x, ri.y + 18.0, ri.w, 22.0), 15.0, TextWeight::Bold, TextAlign::Left, p.accent_blue);
            let bw2 = (ri.w - 6.0) * 0.5;
            draw_colored_pill(c, hits, RectF::new(ri.x, ri.bottom() - 22.0, bw2, 22.0), "Ganti", None, p.card_hover_bg, p.text_primary, UiAction::FinanceCycleCurrency);
            draw_colored_pill(c, hits, RectF::new(ri.x + bw2 + 6.0, ri.bottom() - 22.0, bw2, 22.0), "Live", None, p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::FinanceRefreshRates);
        }
        3 => {
            // Asisten AI BYOK 4-Mode (Tanya / Ringkas / Rapikan / Terjemah) + Model Lite/Flash + Input Langsung
            draw_card(c, body, 14.0, p, false);
            let bi = body.inset(9.0);
            c.draw_text_top(
                if state.ai_key_configured {
                    "Asisten AI Gemini (BYOK DPAPI)"
                } else {
                    "Asisten AI Gemini (Belum ada Key)"
                },
                RectF::new(bi.x, bi.y, (bi.w - 116.0).max(90.0), 16.0),
                10.8,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_blue,
            );
            draw_colored_pill(c, hits, RectF::new(bi.right() - 112.0, bi.y - 1.0, 58.0, 17.0), state.settings.ai_mode.label_id(), None, p.accent_blue.with_alpha(0.24), p.accent_blue, UiAction::AiCycleMode);
            draw_colored_pill(c, hits, RectF::new(bi.right() - 50.0, bi.y - 1.0, 50.0, 17.0), if state.settings.ai_model_fast { "Lite" } else { "Flash" }, None, p.card_hover_bg, p.text_secondary, UiAction::AiToggleModel);
            c.draw_text_top(
                &truncate_label(&state.ai_reply_preview, 96),
                RectF::new(bi.x, bi.y + 20.0, bi.w, 26.0),
                9.8,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_primary,
            );
            let bw3 = (bi.w - 10.0) / 3.0;
            draw_colored_pill(c, hits, RectF::new(bi.x, bi.bottom() - 22.0, bw3, 22.0), "+ API Key", None, p.card_hover_bg, p.accent_amber, UiAction::OpenInlineInput(InlineInputMode::AiSetApiKey));
            draw_colored_pill(c, hits, RectF::new(bi.x + bw3 + 5.0, bi.bottom() - 22.0, bw3, 22.0), "Ketik AI", None, p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::OpenInlineInput(InlineInputMode::AiAskPrompt));
            draw_colored_pill(c, hits, RectF::new(bi.x + (bw3 + 5.0) * 2.0, bi.bottom() - 22.0, bw3, 22.0), "Proses Clip", None, p.accent_green.with_alpha(0.24), p.accent_green, UiAction::ToolAiAskClipboard);
        }
        4 => {
            // Launcher Aplikasi Berikon Asli Windows + Paginasi + Tombol Atur Pin + Launchpad
            let vis_indices = state.visible_launcher_indices();
            let bar_h = 19.0;
            let grid_h = (body.h - bar_h - 4.0).max(46.0);
            if vis_indices.is_empty() {
                draw_card(c, RectF::new(body.x, body.y, body.w, grid_h), 14.0, p, false);
                c.draw_text(
                    "Memindai aplikasi Start Menu & Desktop...",
                    RectF::new(body.x, body.y, body.w, grid_h),
                    10.5,
                    TextWeight::Medium,
                    TextAlign::Center,
                    p.text_secondary,
                );
            } else {
                let cols = 3usize;
                let rows = 2usize;
                let g = 5.0;
                let per_page = cols * rows;
                let total_pages = vis_indices.len().div_ceil(per_page).max(1);
                let cur_page = state.launcher_page.min(total_pages - 1);
                let cw = (body.w - g * (cols as f32 - 1.0)) / (cols as f32);
                let ch = (grid_h - g * (rows as f32 - 1.0)) / (rows as f32);
                const ACCENTS: [u32; 6] = [0x0A84FF, 0x30D158, 0xFF9F0A, 0xBF5AF2, 0x64D2FF, 0xFF453A];

                for (slot_i, &app_idx) in vis_indices
                    .iter()
                    .skip(cur_page * per_page)
                    .take(per_page)
                    .enumerate()
                {
                    let Some(app) = state.launcher_apps.get(app_idx) else {
                        continue;
                    };
                    let col = (slot_i % cols) as f32;
                    let row = (slot_i / cols) as f32;
                    let r = RectF::new(body.x + col * (cw + g), body.y + row * (ch + g), cw, ch);
                    let act = UiAction::LaunchApp(app_idx);
                    let hov = state.hovered_action == Some(act);
                    draw_card(c, r, 11.0, p, hov);

                    // Ikon aplikasi Windows asli di kiri ubin!
                    let icon_sz = (ch - 10.0).clamp(16.0, 22.0);
                    let ic_r = RectF::new(r.x + 7.0, r.center_y() - icon_sz * 0.5, icon_sz, icon_sz);
                    if let Some(bmp) = &app.icon {
                        let _ = c.draw_bgra_bitmap(bmp, ic_r, 4.0);
                    } else {
                        c.fill_rounded_rect(ic_r, 5.0, Rgba::from_hex(ACCENTS[app_idx % ACCENTS.len()], 0.90));
                        let init: String = app
                            .name
                            .chars()
                            .filter(|c| c.is_alphanumeric())
                            .take(2)
                            .collect::<String>()
                            .to_uppercase();
                        c.draw_text(&init, ic_r, 8.8, TextWeight::Bold, TextAlign::Center, Rgba::from_hex(0xFFFFFF, 1.0));
                    }

                    c.draw_text(
                        &truncate_label(&app.name, 13),
                        RectF::new(ic_r.right() + 6.0, r.y, (r.right() - ic_r.right() - 10.0).max(32.0), r.h),
                        10.2,
                        TextWeight::SemiBold,
                        TextAlign::Left,
                        p.text_primary,
                    );
                    hits.push(r, act);
                }

                // Mikro-bar bawah: [‹] [Hal X/Y] [›] ... [Atur] [Launchpad]
                let fy = body.bottom() - bar_h;
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(body.x, fy, 22.0, bar_h),
                    "‹",
                    None,
                    p.card_bg,
                    if cur_page > 0 { p.text_primary } else { p.text_muted },
                    UiAction::LauncherPageDelta(-1),
                );
                let pin_note = if state.settings.launcher_pinned.is_empty() {
                    format!("Hal {}/{}", cur_page + 1, total_pages)
                } else {
                    format!("Pin · {}/{}", cur_page + 1, total_pages)
                };
                c.draw_text(
                    &pin_note,
                    RectF::new(body.x + 24.0, fy, 74.0, bar_h),
                    9.2,
                    TextWeight::Medium,
                    TextAlign::Center,
                    p.text_secondary,
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(body.x + 100.0, fy, 22.0, bar_h),
                    "›",
                    None,
                    p.card_bg,
                    if cur_page + 1 < total_pages { p.text_primary } else { p.text_muted },
                    UiAction::LauncherPageDelta(1),
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(body.right() - 128.0, fy, 54.0, bar_h),
                    "Atur",
                    None,
                    p.accent_blue.with_alpha(0.22),
                    p.accent_blue,
                    UiAction::OpenLauncherSettings,
                );
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(body.right() - 70.0, fy, 70.0, bar_h),
                    "Launchpad",
                    None,
                    p.card_hover_bg,
                    p.text_primary,
                    UiAction::ToggleLaunchpad,
                );
            }
        }
        _ => {
            // Filter 0: Pusat Notifikasi Windows Nyata ala Aya Notch Pro (#09) + Mode Senyap + Banner Win + Clipboard
            let left_w = body.w * 0.63;
            let left = RectF::new(body.x, body.y, left_w, body.h);
            let right = RectF::new(left.right() + 7.0, body.y, body.w - left_w - 7.0, body.h);

            draw_card(c, left, 14.0, p, false);
            let li = left.inset(7.0);
            // Baris filter mini: [Semua] [Belum] [Pesan] [Sistem] ... [✓]
            let f_tabs = [
                ("Semua", NotifFilterTab::All),
                ("Belum", NotifFilterTab::Unread),
                ("Pesan", NotifFilterTab::Messages),
                ("Sistem", NotifFilterTab::System),
            ];
            let mut fx = li.x;
            for (lbl, tab) in f_tabs {
                let fw = if lbl.len() <= 5 { 40.0 } else { 44.0 };
                let act = UiAction::NotifSetFilter(tab);
                let is_sel = state.notif_center.filter == tab;
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(fx, li.y, fw, 16.0),
                    lbl,
                    None,
                    if is_sel { p.accent_blue } else { p.card_hover_bg },
                    if is_sel { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
                    act,
                );
                fx += fw + 3.0;
            }
            if state.unread_notifications > 0 {
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(li.right() - 36.0, li.y, 36.0, 16.0),
                    "✓Baca",
                    None,
                    p.accent_green.with_alpha(0.22),
                    p.accent_green,
                    UiAction::NotifMarkAllRead,
                );
            }

            let visible_notifs = state.notif_center.filtered_items();
            if visible_notifs.is_empty() {
                let bell_bg = RectF::new(li.center_x() - 10.0, li.y + 22.0, 20.0, 20.0);
                c.fill_rounded_rect(bell_bg, 10.0, p.accent_blue.with_alpha(0.22));
                draw_icon(c, IconKind::Bell, bell_bg.inset(4.5), p.text_primary);
                c.draw_text_top(
                    "Belum ada notifikasi",
                    RectF::new(li.x, li.y + 44.0, li.w, 15.0),
                    10.2,
                    TextWeight::SemiBold,
                    TextAlign::Center,
                    p.text_primary,
                );
            } else {
                for (i, item) in visible_notifs.iter().take(3).enumerate() {
                    let ry = li.y + 20.0 + (i as f32) * 18.0;
                    let row = RectF::new(li.x, ry, (li.w - 18.0).max(80.0), 16.5);
                    let brand_col = Rgba::from_hex(
                        app_brand_color_for_context(
                            &item.app_name,
                            &item.app_id,
                            &item.title,
                            &item.body,
                        ),
                        if item.unread { 1.0 } else { 0.42 },
                    );
                    c.fill_circle(row.x + 3.5, row.center_y(), if item.unread { 3.0 } else { 2.2 }, brand_col);
                    let tx = row.x + 9.5;
                    let summary = if item.body.is_empty() {
                        format!("{}: {}", item.app_name, item.title)
                    } else {
                        format!("{} · {} — {}", item.app_name, item.title, item.body)
                    };
                    c.draw_text(
                        &truncate_label(&summary, 36),
                        RectF::new(tx, row.y, (row.right() - tx).max(40.0), row.h),
                        9.4,
                        if item.unread { TextWeight::SemiBold } else { TextWeight::Regular },
                        TextAlign::Left,
                        if item.unread { p.text_primary } else { p.text_secondary },
                    );
                    hits.push(row, UiAction::NotifMarkRead(item.id));
                    draw_colored_pill(
                        c,
                        hits,
                        RectF::new(li.right() - 16.0, ry + 0.5, 16.0, 15.0),
                        "×",
                        None,
                        p.card_hover_bg,
                        p.text_muted,
                        UiAction::NotifDismiss(item.id),
                    );
                }
            }

            draw_card(c, right, 14.0, p, false);
            let ri = right.inset(8.0);
            c.draw_text("Mode Senyap", RectF::new(ri.x, ri.y, (ri.w - 34.0).max(50.0), 16.0), 9.6, TextWeight::SemiBold, TextAlign::Left, p.text_primary);
            draw_ios_toggle(c, hits, RectF::new(ri.right() - 30.0, ri.y, 30.0, 16.0), state.quiet_mode, UiAction::ToggleQuietMode, p);

            c.draw_text("Banner Win", RectF::new(ri.x, ri.y + 21.0, (ri.w - 34.0).max(50.0), 16.0), 9.6, TextWeight::SemiBold, TextAlign::Left, p.text_primary);
            draw_ios_toggle(c, hits, RectF::new(ri.right() - 30.0, ri.y + 21.0, 30.0, 16.0), state.settings.hide_windows_banners, UiAction::ToggleHideWindowsBanners, p);

            if let Some(first_clip) = state.clipboard.entries.first() {
                let prefix = if first_clip.is_files() { "File: " } else { "Clip: " };
                c.draw_text_top(
                    &format!("{prefix}{}", truncate_label(&first_clip.display_summary(), 15)),
                    RectF::new(ri.x, ri.y + 42.0, ri.w, 13.0),
                    8.8,
                    TextWeight::Regular,
                    TextAlign::Left,
                    if first_clip.is_files() { p.accent_green } else { p.text_secondary },
                );
                let bw = (ri.w - 4.0) * 0.5;
                draw_colored_pill(c, hits, RectF::new(ri.x, ri.bottom() - 17.0, bw, 17.0), "Salin", None, p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::ClipboardCopy(0));
                draw_colored_pill(c, hits, RectF::new(ri.x + bw + 4.0, ri.bottom() - 17.0, bw, 17.0), "Hapus", None, p.card_hover_bg, p.text_secondary, UiAction::ClipboardClear);
            } else {
                let priv_line = match (&state.cam_app, &state.mic_app) {
                    (Some(cam), _) => format!("Kam: {}", truncate_label(cam, 14)),
                    (None, Some(mic)) => format!("Mik: {}", truncate_label(mic, 14)),
                    (None, None) => "Privasi aman · 0 aktif".to_string(),
                };
                c.draw_text_top(&priv_line, RectF::new(ri.x, ri.bottom() - 14.0, ri.w, 13.0), 9.0, TextWeight::Medium, TextAlign::Left, if state.cam_active || state.mic_active { p.accent_amber } else { p.text_muted });
            }
        }
    }
}

/// Halaman Sistem: Toggle antara `Monitor & Token AI` dan `Control Center & Dock Pro Suite`.
fn render_system_page(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    if state.system_sub_tab == 1 {
        // Control Center Cepat + Suite Pro (Dock, Standby, Desktop Widget, Wallpaper, Volume, Kecerahan, Daya)
        let g = 6.0;
        let top_h = 20.0;
        c.draw_text_top(
            "Control Center & Suite Pro",
            RectF::new(area.x, area.y, (area.w - 76.0).max(120.0), top_h),
            11.5,
            TextWeight::Bold,
            TextAlign::Left,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.right() - 72.0, area.y, 72.0, 19.0),
            "‹ Monitor",
            None,
            p.card_bg,
            p.accent_blue,
            UiAction::ToggleSystemSubTab,
        );

        let by = area.y + 24.0;
        let bh = (area.bottom() - by).max(54.0);
        let row_h = (bh - g) * 0.5;
        let col_w = (area.w - g * 3.0) / 4.0;

        // Baris 1: Volume-, Volume+, Dock macOS, Top Bar macOS
        draw_colored_pill(c, hits, RectF::new(area.x, by, col_w, row_h), &format!("Vol - ({}%)", state.master_volume_pct), None, p.card_bg, p.text_primary, UiAction::MasterVolumeStep(-10));
        draw_colored_pill(c, hits, RectF::new(area.x + col_w + g, by, col_w, row_h), "Vol +", None, p.card_bg, p.text_primary, UiAction::MasterVolumeStep(10));
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.x + (col_w + g) * 2.0, by, col_w, row_h),
            if state.settings.dock_enabled { "Dock ON" } else { "Dock" },
            None,
            if state.settings.dock_enabled { p.accent_blue } else { p.card_bg },
            if state.settings.dock_enabled { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
            UiAction::ToggleDock,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.x + (col_w + g) * 3.0, by, col_w, row_h),
            if state.settings.topbar_enabled { "TopBar ON" } else { "Top Bar" },
            None,
            if state.settings.topbar_enabled { p.accent_blue } else { p.card_bg },
            if state.settings.topbar_enabled { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
            UiAction::ToggleTopBar,
        );

        // Baris 2: Launchpad, Standby, Widget Desktop, Kunci PC
        let r2y = by + row_h + g;
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.x, r2y, col_w, row_h),
            "Launchpad",
            None,
            if state.launchpad_open { p.accent_blue } else { p.card_bg },
            if state.launchpad_open { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.accent_blue },
            UiAction::ToggleLaunchpad,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.x + col_w + g, r2y, col_w, row_h),
            "Standby",
            None,
            if state.standby_open { p.accent_amber } else { p.card_bg },
            if state.standby_open { Rgba::from_hex(0x000000, 1.0) } else { p.text_primary },
            UiAction::ToggleStandby,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(area.x + (col_w + g) * 2.0, r2y, col_w, row_h),
            if state.settings.desktop_widget_enabled { "Widget ON" } else { "Widget" },
            None,
            if state.settings.desktop_widget_enabled { p.accent_green.with_alpha(0.24) } else { p.card_bg },
            if state.settings.desktop_widget_enabled { p.accent_green } else { p.text_secondary },
            UiAction::ToggleDesktopWidget,
        );
        draw_colored_pill(c, hits, RectF::new(area.x + (col_w + g) * 3.0, r2y, col_w, row_h), "Kunci PC", None, p.accent_red.with_alpha(0.22), p.accent_red, UiAction::ControlCenterLockPc);
        return;
    }

    let gap = 8.0;
    let cw = ((area.w - gap * 2.0) / 3.0).max(96.0);
    let cards = [
        RectF::new(area.x, area.y + 2.0, cw, area.h - 4.0),
        RectF::new(area.x + cw + gap, area.y + 2.0, cw, area.h - 4.0),
        RectF::new(area.x + 2.0 * (cw + gap), area.y + 2.0, cw, area.h - 4.0),
    ];

    // Kartu 1: CPU & RAM
    draw_card(c, cards[0], 14.0, p, false);
    let i0 = cards[0].inset(9.0);
    draw_icon(c, IconKind::Cpu, RectF::new(i0.x, i0.y, 15.0, 15.0), p.accent_blue);
    c.draw_text_top("Perangkat", RectF::new(i0.x + 20.0, i0.y, i0.w - 20.0, 16.0), 10.8, TextWeight::Bold, TextAlign::Left, p.text_primary);
    c.draw_text_top(&format!("CPU {}%", state.cpu_pct), RectF::new(i0.x, i0.y + 22.0, i0.w, 15.0), 10.2, TextWeight::SemiBold, TextAlign::Left, p.text_primary);
    draw_progress_bar(c, RectF::new(i0.x, i0.y + 39.0, i0.w, 4.0), f32::from(state.cpu_pct) / 100.0, Rgba::from_hex(0xFFFFFF, 0.12), p.accent_blue);
    c.draw_text_top(&format!("RAM {}%", state.ram_pct), RectF::new(i0.x, i0.y + 49.0, i0.w, 15.0), 10.2, TextWeight::SemiBold, TextAlign::Left, p.text_secondary);
    draw_progress_bar(c, RectF::new(i0.x, i0.y + 66.0, i0.w, 4.0), f32::from(state.ram_pct) / 100.0, Rgba::from_hex(0xFFFFFF, 0.12), p.accent_green);
    let ram_foot = if state.ram_total_gb > 0.1 {
        format!("{:.1}/{:.0} GB", state.ram_used_gb, state.ram_total_gb)
    } else {
        "Lokal 0 soket".to_string()
    };
    c.draw_text_top(&ram_foot, RectF::new(i0.x, i0.bottom() - 14.0, i0.w, 14.0), 9.2, TextWeight::Regular, TextAlign::Left, p.text_muted);

    // Kartu 2: Token AI Claude & Codex + Estimasi USD + Sisa Limit
    draw_card(c, cards[1], 14.0, p, false);
    let i1 = cards[1].inset(9.0);
    draw_icon(c, IconKind::Spark, RectF::new(i1.x, i1.y, 15.0, 15.0), p.accent_green);
    c.draw_text_top("Token AI", RectF::new(i1.x + 20.0, i1.y, i1.w - 20.0, 16.0), 10.8, TextWeight::Bold, TextAlign::Left, p.text_primary);
    c.draw_text_top(&format_tokens_short(state.ai_tokens_today), RectF::new(i1.x, i1.y + 20.0, i1.w, 24.0), 19.0, TextWeight::Bold, TextAlign::Left, p.accent_green);
    c.draw_text_top(
        &format!("Claude {} · ~${:.2}", format_tokens_short(state.claude_tokens_today), state.ai_est_cost_usd),
        RectF::new(i1.x, i1.y + 49.0, i1.w, 14.0),
        9.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );
    let codex_foot = match state.codex_limit_pct {
        Some(pct) => format!("Codex {} ({pct}% lim)", format_tokens_short(state.codex_tokens_today)),
        None => format!("Codex {}", format_tokens_short(state.codex_tokens_today)),
    };
    c.draw_text_top(&codex_foot, RectF::new(i1.x, i1.bottom() - 14.0, i1.w, 14.0), 9.2, TextWeight::Regular, TextAlign::Left, p.text_muted);

    // Kartu 3: Privasi + Tombol Cepat Control Center & Pro Suite
    draw_card(c, cards[2], 14.0, p, false);
    let i2 = cards[2].inset(9.0);
    draw_icon(c, IconKind::Shield, RectF::new(i2.x, i2.y, 15.0, 15.0), p.accent_amber);
    c.draw_text_top("Privasi", RectF::new(i2.x + 20.0, i2.y, i2.w - 20.0, 16.0), 10.8, TextWeight::Bold, TextAlign::Left, p.text_primary);

    c.fill_circle(i2.x + 4.0, i2.y + 30.0, 3.0, if state.cam_active { p.accent_green } else { p.text_muted.with_alpha(0.4) });
    let cam_lbl = match &state.cam_app {
        Some(a) => format!("Kam: {}", truncate_label(a, 10)),
        None => "Kamera: Mati".to_string(),
    };
    c.draw_text_top(&cam_lbl, RectF::new(i2.x + 12.0, i2.y + 23.0, i2.w - 12.0, 14.0), 9.8, TextWeight::Medium, TextAlign::Left, p.text_primary);

    c.fill_circle(i2.x + 4.0, i2.y + 47.0, 3.0, if state.mic_active { p.accent_amber } else { p.text_muted.with_alpha(0.4) });
    let mic_lbl = match &state.mic_app {
        Some(a) => format!("Mik: {}", truncate_label(a, 10)),
        None => "Mik: Mati".to_string(),
    };
    c.draw_text_top(&mic_lbl, RectF::new(i2.x + 12.0, i2.y + 40.0, i2.w - 12.0, 14.0), 9.8, TextWeight::Medium, TextAlign::Left, p.text_secondary);

    draw_colored_pill(
        c,
        hits,
        RectF::new(i2.x, i2.bottom() - 22.0, i2.w, 22.0),
        "Kontrol & Pro ›",
        None,
        p.accent_blue.with_alpha(0.24),
        p.accent_blue,
        UiAction::ToggleSystemSubTab,
    );
}

fn format_ms_mmss(ms: u64) -> String {
    let total_secs = ms / 1_000;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

fn format_tokens_short(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", (n as f64) / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
