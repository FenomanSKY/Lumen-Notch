// [Diubah oleh Gemini - 2026-12-13] Floating Lyrics 2-baris (aktif + pratinjau bait berikut + status muat + tombol muat ulang) & permukaan Windows Pro Suite

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use crate::widgets::{draw_card, draw_colored_pill, draw_progress_bar, HitMap};
use notch_core::calendar_id::format_bytes_short;
use notch_core::dock::{
    solve_dock_layout, DesktopWidgetInstance, DesktopWidgetKind, DisplayProjectionMode, DockLayout,
    DockMaterial, DockStackKind,
};
use notch_core::layout::RectF;
use notch_core::navigation::{format_hsl_from_rgb, LyricsLoadStatus, ShellState, UiAction};
use notch_core::prayer::format_hm;
use notch_core::settings::DesktopWidgetMode;
use notch_core::theme::{Rgba, ThemePalette};

/// Merender Bottom Dock ala macOS dengan magnification mulus & indikator aplikasi berjalan.
pub fn render_dock_window(
    c: &Canvas<'_>,
    canvas_w: f32,
    canvas_h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> DockLayout {
    c.clear_transparent();
    let count = state.dock_items.len().max(1);
    let layout = solve_dock_layout(
        canvas_w,
        canvas_h,
        count,
        state.dock_hover_x,
        state.settings.dock_magnify,
    );

    // Bayangan lembut & pil kaca Dock sesuai Material (Liquid Glass / Apple OLED / Datar)
    let (dock_bg, dock_border) = match state.settings.dock_material {
        DockMaterial::LiquidGlass => (Rgba::from_hex(0x12151E, 0.84), Rgba::from_hex(0xFFFFFF, 0.22)),
        DockMaterial::AppleOled => (Rgba::from_hex(0x030305, 0.96), Rgba::from_hex(0xFFFFFF, 0.12)),
        DockMaterial::Flat => (Rgba::from_hex(0x1B1E28, 0.96), Rgba::from_hex(0xFFFFFF, 0.08)),
    };
    c.fill_rounded_rect(
        RectF::new(
            layout.shell.x,
            layout.shell.y + 2.0,
            layout.shell.w,
            layout.shell.h,
        ),
        20.0,
        Rgba::from_hex(0x000000, 0.34),
    );
    c.fill_rounded_rect(layout.shell, 20.0, dock_bg);
    c.stroke_rounded_rect(layout.shell, 20.0, 1.0, dock_border);

    let focused_tip_idx = layout
        .items
        .iter()
        .filter(|it| it.scale > 1.08)
        .max_by(|a, b| a.scale.total_cmp(&b.scale))
        .map(|it| it.index);

    for item_geo in &layout.items {
        let Some(app) = state.dock_items.get(item_geo.index) else {
            continue;
        };
        let r = item_geo.rect;
        if let Some(bmp) = &app.icon {
            c.fill_rounded_rect(r, 12.0, Rgba::from_hex(0x1C1E26, 0.82));
            c.stroke_rounded_rect(r, 12.0, 0.8, Rgba::from_hex(0xFFFFFF, 0.16));
            let _ = c.draw_bgra_bitmap(bmp, r.inset(5.0), 8.0);
        } else {
            let bg = Rgba::from_hex(app.accent_hex, 0.92);
            c.fill_rounded_rect(r, 12.0, bg);
            c.stroke_rounded_rect(r, 12.0, 0.9, Rgba::from_hex(0xFFFFFF, 0.24));

            let initials: String = app
                .name
                .chars()
                .filter(|ch| ch.is_alphanumeric())
                .take(2)
                .collect::<String>()
                .to_uppercase();
            let glyph = if initials.is_empty() {
                "A".to_string()
            } else {
                initials
            };
            c.draw_text(
                &glyph,
                r,
                (15.0 * item_geo.scale).min(21.0),
                TextWeight::Bold,
                TextAlign::Center,
                Rgba::from_hex(0xFFFFFF, 1.0),
            );
        }

        // Titik indikator putih kecil di bawah aplikasi berjalan (khas macOS Dock)
        if app.running {
            c.fill_circle(r.center_x(), layout.shell.bottom() - 3.5, 2.2, p.text_primary);
        }

        // Tooltip hanya untuk 1 ikon paling fokus (autentik macOS Dock, 0 tumpuk)
        if focused_tip_idx == Some(item_geo.index) {
            let tip_w = (app.name.chars().count() as f32 * 6.5 + 18.0).clamp(56.0, 140.0);
            let tip = RectF::new(
                (r.center_x() - tip_w * 0.5).clamp(4.0, canvas_w - tip_w - 4.0),
                (r.y - 24.0).max(2.0),
                tip_w,
                20.0,
            );
            c.fill_rounded_rect(tip, 8.0, Rgba::from_hex(0x0B0C10, 0.95));
            c.stroke_rounded_rect(tip, 8.0, 0.8, Rgba::from_hex(0xFFFFFF, 0.14));
            c.draw_text(
                &app.name,
                tip,
                10.0,
                TextWeight::SemiBold,
                TextAlign::Center,
                p.text_primary,
            );
        }

        hits.push(r, UiAction::DockActivateItem(item_geo.index));
    }

    // Pemisah tipis + tumpukan Downloads & Recycle Bin khas macOS Dock
    c.draw_line(
        layout.divider_x,
        layout.shell.y + 12.0,
        layout.divider_x,
        layout.shell.bottom() - 12.0,
        1.0,
        Rgba::from_hex(0xFFFFFF, 0.16),
    );
    let dl = layout.downloads_rect;
    let dl_open = state.dock_stack_open == Some(DockStackKind::Downloads);
    c.fill_rounded_rect(
        dl,
        12.0,
        if dl_open { p.accent_blue.with_alpha(0.32) } else { Rgba::from_hex(0x132A46, 0.92) },
    );
    c.stroke_rounded_rect(dl, 12.0, if dl_open { 1.3 } else { 0.9 }, p.accent_blue.with_alpha(0.65));
    draw_icon(c, IconKind::Folder, dl.inset(10.0), p.accent_blue);
    hits.push(dl, UiAction::DockToggleStack(DockStackKind::Downloads));

    let tr = layout.trash_rect;
    let tr_open = state.dock_stack_open == Some(DockStackKind::RecycleBin);
    c.fill_rounded_rect(
        tr,
        12.0,
        if tr_open { p.accent_amber.with_alpha(0.24) } else { Rgba::from_hex(0x23252E, 0.92) },
    );
    c.stroke_rounded_rect(
        tr,
        12.0,
        if tr_open { 1.3 } else { 0.9 },
        if tr_open { p.accent_amber } else { Rgba::from_hex(0xFFFFFF, 0.16) },
    );
    // Ikon keranjang sampah vektor bersih (tutup + badan + garis vertikal)
    let ti = tr.inset(12.0);
    c.draw_line(ti.x, ti.y + 3.0, ti.right(), ti.y + 3.0, 1.5, p.text_secondary);
    c.draw_line(ti.center_x() - 3.0, ti.y, ti.center_x() + 3.0, ti.y, 1.5, p.text_secondary);
    c.stroke_rounded_rect(RectF::new(ti.x + 2.0, ti.y + 5.0, ti.w - 4.0, ti.h - 5.0), 2.5, 1.4, p.text_secondary);
    c.draw_line(ti.center_x() - 2.5, ti.y + 8.0, ti.center_x() - 2.5, ti.bottom() - 2.5, 1.1, p.text_secondary);
    c.draw_line(ti.center_x() + 2.5, ti.y + 8.0, ti.center_x() + 2.5, ti.bottom() - 2.5, 1.1, p.text_secondary);
    if state.recycle_bin_stats.item_count > 0 {
        let badge = RectF::new(tr.right() - 16.0, tr.y - 2.0, 18.0, 13.0);
        c.fill_rounded_rect(badge, 6.5, p.accent_amber);
        let cnt = state.recycle_bin_stats.item_count.min(99).to_string();
        c.draw_text(&cnt, badge, 8.2, TextWeight::Bold, TextAlign::Center, Rgba::from_hex(0x000000, 1.0));
    }
    hits.push(tr, UiAction::DockToggleStack(DockStackKind::RecycleBin));

    layout
}

/// Merender Floating Lyrics Window transparan melayang ala Aya (`MacBookNotchV2Lyrics`).
pub fn render_floating_lyrics_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(6.0, 4.0, (w - 12.0).max(120.0), (h - 8.0).max(40.0));
    c.fill_rounded_rect(shell, 18.0, p.shell_bg.with_alpha(0.92));
    c.stroke_rounded_rect(shell, 18.0, 0.9, Rgba::from_hex(0xFFFFFF, 0.12));

    let text_x = shell.x + 14.0;
    let text_w = (shell.w - 72.0).max(80.0);
    let (_, cur_l, next_l) = state.current_lyric_window();
    if let Some(cur) = cur_l {
        if let Some(next) = next_l {
            c.draw_text(
                cur,
                RectF::new(text_x, shell.y + 4.0, text_w, 22.0),
                12.8,
                TextWeight::Bold,
                TextAlign::Center,
                p.text_primary,
            );
            c.draw_text(
                next,
                RectF::new(text_x, shell.y + 25.0, text_w, 16.0),
                9.6,
                TextWeight::Medium,
                TextAlign::Center,
                p.text_secondary.with_alpha(0.75),
            );
        } else {
            c.draw_text(
                cur,
                RectF::new(text_x, shell.y + 4.0, text_w, shell.h - 8.0),
                13.2,
                TextWeight::SemiBold,
                TextAlign::Center,
                p.text_primary,
            );
        }
    } else if let Some(upcoming) = next_l {
        c.draw_text(
            "♪ Intro musik…",
            RectF::new(text_x, shell.y + 4.0, text_w, 20.0),
            11.8,
            TextWeight::Bold,
            TextAlign::Center,
            p.accent_green,
        );
        c.draw_text(
            upcoming,
            RectF::new(text_x, shell.y + 24.0, text_w, 16.0),
            9.6,
            TextWeight::Medium,
            TextAlign::Center,
            p.text_secondary.with_alpha(0.8),
        );
    } else {
        let fallback = match state.lyrics_status {
            LyricsLoadStatus::Loading => "Mencari lirik sinkron dari LRCLIB…",
            LyricsLoadStatus::NotFound => "Lirik belum tersedia di LRCLIB",
            _ => "Menunggu lagu diputar untuk lirik otomatis…",
        };
        c.draw_text(
            fallback,
            RectF::new(text_x, shell.y + 4.0, text_w, shell.h - 8.0),
            12.0,
            TextWeight::Medium,
            TextAlign::Center,
            p.text_secondary,
        );
    }

    let reload_r = RectF::new(shell.right() - 52.0, shell.center_y() - 10.0, 20.0, 20.0);
    draw_colored_pill(
        c,
        hits,
        reload_r,
        "↻",
        None,
        p.card_bg,
        p.accent_blue,
        UiAction::LyricsReload,
    );
    let close_r = RectF::new(shell.right() - 28.0, shell.center_y() - 10.0, 20.0, 20.0);
    draw_colored_pill(
        c,
        hits,
        close_r,
        "×",
        None,
        p.card_bg,
        p.text_secondary,
        UiAction::ToggleFloatingLyrics,
    );
    shell
}

/// Merender Teleprompter Kamera di bawah notch (`MacBookNotchV2Prompter`).
pub fn render_prompter_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(6.0, 4.0, (w - 12.0).max(200.0), (h - 8.0).max(110.0));
    c.fill_rounded_rect(shell, 20.0, Rgba::from_hex(0x050608, 0.94));
    c.stroke_rounded_rect(shell, 20.0, 1.0, p.accent_blue.with_alpha(0.35));

    // Header kontrol Teleprompter
    let hy = shell.y + 8.0;
    c.draw_text_top(
        &format!(
            "Teleprompter · {:.0} px/d",
            state.prompter.speed_px_per_sec
        ),
        RectF::new(shell.x + 14.0, hy + 2.0, 180.0, 18.0),
        11.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_blue,
    );

    let bx = shell.right() - 14.0;
    let r_close = RectF::new(bx - 22.0, hy, 22.0, 22.0);
    let r_clip = RectF::new(r_close.x - 68.0, hy, 62.0, 22.0);
    let r_fast = RectF::new(r_clip.x - 28.0, hy, 24.0, 22.0);
    let r_slow = RectF::new(r_fast.x - 28.0, hy, 24.0, 22.0);
    let r_play = RectF::new(r_slow.x - 58.0, hy, 54.0, 22.0);

    draw_colored_pill(
        c,
        hits,
        r_play,
        if state.prompter.playing { "Jeda" } else { "Mulai" },
        None,
        if state.prompter.playing { p.accent_amber } else { p.accent_blue },
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::PrompterTogglePlay,
    );
    draw_colored_pill(c, hits, r_slow, "-", None, p.card_bg, p.text_primary, UiAction::PrompterSpeedDelta(-1));
    draw_colored_pill(c, hits, r_fast, "+", None, p.card_bg, p.text_primary, UiAction::PrompterSpeedDelta(1));
    draw_colored_pill(c, hits, r_clip, "Tempel", None, p.card_bg, p.text_secondary, UiAction::PrompterLoadClipboard);
    draw_colored_pill(c, hits, r_close, "×", None, p.card_bg, p.text_secondary, UiAction::ToolTogglePrompter);

    // Isi naskah bergulir
    let body = RectF::new(shell.x + 16.0, hy + 30.0, shell.w - 32.0, shell.h - 46.0);
    let line_h = state.prompter.font_size * 1.45;
    let skip_lines = ((state.prompter.scroll_px / line_h).floor() as usize).min(2000);
    let visible: String = state
        .prompter
        .script
        .lines()
        .skip(skip_lines)
        .take(5)
        .collect::<Vec<_>>()
        .join("\n");
    c.draw_text_top(
        &visible,
        body,
        state.prompter.font_size,
        TextWeight::Medium,
        TextAlign::Center,
        p.text_primary,
    );

    shell
}

/// Merender Layar Standby Mode ala Apple StandBy / Aya Standby (`MacBookNotchV2Standby`).
pub fn render_standby_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    c.clear_color(Rgba::from_hex(0x000000, 1.0));
    let left = RectF::new(w * 0.08, h * 0.22, w * 0.44, h * 0.56);
    let right = RectF::new(w * 0.56, h * 0.22, w * 0.36, h * 0.56);

    c.draw_text(
        &state.live_clock,
        RectF::new(left.x, left.y, left.w, left.h * 0.65),
        118.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &format!("{}  ·  {}°C {}", state.live_date, state.weather_temp_c, state.weather_desc),
        RectF::new(left.x + 4.0, left.y + left.h * 0.66, left.w, 34.0),
        22.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );

    draw_card(c, right, 28.0, p, false);
    let ri = right.inset(24.0);
    c.draw_text_top(
        &format!("Salat Berikutnya: {}", state.next_prayer),
        RectF::new(ri.x, ri.y, ri.w, 28.0),
        18.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_green,
    );
    c.draw_text_top(
        &format!("Streak Bersih: {} hari  ·  Air: {}%", state.streak_days, state.wellness.water_pct()),
        RectF::new(ri.x, ri.y + 42.0, ri.w, 26.0),
        15.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.accent_amber,
    );
    c.draw_text_top(
        &format!("Musik: {} — {}", state.music_title, state.music_artist),
        RectF::new(ri.x, ri.y + 84.0, ri.w, 24.0),
        14.0,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        &state.daily_quote.text,
        RectF::new(ri.x, ri.y + 128.0, ri.w, (ri.h - 170.0).max(40.0)),
        13.0,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(ri.right() - 140.0, ri.bottom() - 36.0, 140.0, 34.0),
        "Keluar (Esc)",
        None,
        p.card_hover_bg,
        p.text_primary,
        UiAction::ToggleStandby,
    );
}

/// Merender Desktop Widget Melayang Standalone (`MacBookNotchV2Widget`).
pub fn render_desktop_widget_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(4.0, 4.0, (w - 8.0).max(160.0), (h - 8.0).max(100.0));
    c.fill_rounded_rect(shell, 22.0, p.shell_bg.with_alpha(0.94));
    c.stroke_rounded_rect(shell, 22.0, 1.0, Rgba::from_hex(0xFFFFFF, 0.12));

    let inner = shell.inset(12.0);
    c.draw_text_top(
        &state.live_clock,
        RectF::new(inner.x, inner.y - 2.0, 118.0, 34.0),
        27.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 48.0, inner.y, 22.0, 22.0),
        "↻",
        None,
        p.card_bg,
        p.accent_blue,
        UiAction::CycleDesktopWidgetMode,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 22.0, inner.y, 22.0, 22.0),
        "×",
        None,
        p.card_bg,
        p.text_muted,
        UiAction::ToggleDesktopWidget,
    );
    c.draw_text_top(
        &format!("{} · {}°C · {}", state.live_date, state.weather_temp_c, state.settings.widget_mode.label_id()),
        RectF::new(inner.x, inner.y + 34.0, inner.w, 16.0),
        10.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );

    let row1 = RectF::new(inner.x, inner.y + 54.0, inner.w, 22.0);
    match state.settings.widget_mode {
        DesktopWidgetMode::MusicStreak => {
            c.fill_rounded_rect(row1, 8.0, p.accent_blue.with_alpha(0.16));
            draw_icon(c, IconKind::Music, RectF::new(row1.x + 6.0, row1.center_y() - 5.0, 10.0, 10.0), p.accent_blue);
            c.draw_text(&state.music_title, RectF::new(row1.x + 22.0, row1.y, row1.w - 28.0, row1.h), 10.5, TextWeight::SemiBold, TextAlign::Left, p.text_primary);
            c.draw_text_top(&format!("Streak {} hari  ·  {}", state.streak_days, state.music_artist), RectF::new(inner.x, row1.bottom() + 7.0, inner.w, 16.0), 10.0, TextWeight::Medium, TextAlign::Left, p.accent_amber);
        }
        DesktopWidgetMode::SystemGuard => {
            c.fill_rounded_rect(row1, 8.0, p.accent_green.with_alpha(0.16));
            draw_icon(c, IconKind::Shield, RectF::new(row1.x + 6.0, row1.center_y() - 5.0, 10.0, 10.0), p.accent_green);
            c.draw_text(&format!("Guard {} · {} domain", if state.guard.blocker.enabled { "AKTIF" } else { "MATI" }, state.guard.effective_domains().len()), RectF::new(row1.x + 22.0, row1.y, row1.w - 28.0, row1.h), 10.5, TextWeight::SemiBold, TextAlign::Left, p.accent_green);
            c.draw_text_top(&format!("CPU {}%  ·  RAM {}%  ·  AI {}k", state.cpu_pct, state.ram_pct, state.ai_tokens_today / 1000), RectF::new(inner.x, row1.bottom() + 7.0, inner.w, 16.0), 10.0, TextWeight::Medium, TextAlign::Left, p.accent_blue);
        }
        DesktopWidgetMode::AllInOne | DesktopWidgetMode::ClockPrayer => {
            c.fill_rounded_rect(row1, 8.0, p.accent_green.with_alpha(0.16));
            draw_icon(c, IconKind::Crescent, RectF::new(row1.x + 6.0, row1.center_y() - 5.0, 10.0, 10.0), p.accent_green);
            c.draw_text(
                &state.next_prayer,
                RectF::new(row1.x + 22.0, row1.y, row1.w - 28.0, row1.h),
                11.0,
                TextWeight::SemiBold,
                TextAlign::Left,
                p.accent_green,
            );
            c.draw_text_top(
                &format!(
                    "Streak {} hr  ·  Air {}%  ·  Guard {}",
                    state.streak_days,
                    state.wellness.water_pct(),
                    if state.guard.blocker.enabled { "ON" } else { "OFF" }
                ),
                RectF::new(inner.x, row1.bottom() + 7.0, inner.w, 16.0),
                10.0,
                TextWeight::Medium,
                TextAlign::Left,
                p.accent_amber,
            );
        }
    }
    shell
}

/// Merender Sticky Note Melayang di Desktop (`MacBookNotchV2Sticky`).
pub fn render_sticky_note_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(4.0, 4.0, (w - 8.0).max(160.0), (h - 8.0).max(100.0));
    c.fill_rounded_rect(shell, 18.0, Rgba::from_hex(0x161923, 0.96));
    c.stroke_rounded_rect(shell, 18.0, 1.0, p.accent_amber.with_alpha(0.45));

    let inner = shell.inset(12.0);
    let (title, body) = state
        .notes
        .sticky_notes()
        .first()
        .map(|n| (n.title.as_str(), n.body.as_str()))
        .unwrap_or(("Catatan Sematan", "Sematan catatan aktif"));
    c.draw_text_top(
        title,
        RectF::new(inner.x, inner.y, inner.w - 28.0, 18.0),
        12.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.accent_amber,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 20.0, inner.y, 20.0, 20.0),
        "×",
        None,
        p.card_bg,
        p.text_muted,
        UiAction::NoteToggleSticky,
    );
    c.draw_text_top(
        body,
        RectF::new(inner.x, inner.y + 24.0, inner.w, (inner.h - 28.0).max(32.0)),
        11.0,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_primary,
    );
    shell
}

/// Merender Desktop Top Menu Bar ala macOS (`MacBookNotchV2TopBar`) 26 DIP di tepi atas layar.
pub fn render_topbar_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    c.clear_transparent();
    let bar = RectF::new(0.0, 0.0, w, h);
    c.fill_rounded_rect(bar, 0.0, Rgba::from_hex(0x0A0B0F, 0.88));
    c.draw_line(0.0, h - 0.8, w, h - 0.8, 0.8, Rgba::from_hex(0xFFFFFF, 0.10));

    // Kiri: Ikon Notch + Aplikasi Aktif + Judul Jendela
    let logo_r = RectF::new(10.0, 4.0, 18.0, h - 8.0);
    draw_icon(c, IconKind::Spark, logo_r, p.accent_blue);
    hits.push(RectF::new(4.0, 0.0, 30.0, h), UiAction::ToggleLaunchpad);

    let app_name = if state.active_window_app.is_empty() {
        "Desktop"
    } else {
        state.active_window_app.as_str()
    };
    c.draw_text(
        app_name,
        RectF::new(34.0, 0.0, 118.0, h),
        11.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    // Tampilkan menu Win32 asli aplikasi aktif (File · Edit · View · Help) atau judul jendela di kiri
    let max_left_x = (w * 0.5 - 144.0).max(180.0);
    let mut mx = 158.0;
    if !state.active_window_menus.is_empty() {
        for item in state.active_window_menus.iter().take(5) {
            let iw = (item.chars().count() as f32 * 6.5 + 14.0).clamp(36.0, 74.0);
            if mx + iw > max_left_x {
                break;
            }
            c.draw_text(
                item,
                RectF::new(mx, 0.0, iw, h),
                10.3,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
            mx += iw;
        }
    } else if !state.active_window_title.is_empty() && max_left_x > mx + 40.0 {
        c.draw_text(
            &state.active_window_title,
            RectF::new(mx, 0.0, max_left_x - mx, h),
            10.3,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_secondary,
        );
    }

    // Kanan: Guard badge · CPU/RAM · Baterai · Tombol Control Center Flyout + Jam
    let mut rx = w - 10.0;
    let cc_r = RectF::new(rx - 78.0, 3.0, 78.0, h - 6.0);
    draw_colored_pill(
        c,
        hits,
        cc_r,
        &format!("⚙ {}", state.live_clock),
        None,
        if state.cc_flyout_open { p.accent_blue } else { p.card_bg },
        if state.cc_flyout_open { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_primary },
        UiAction::ToggleControlCenterFlyout,
    );
    rx = cc_r.x - 8.0;

    let bat_r = RectF::new(rx - 56.0, 0.0, 56.0, h);
    c.draw_text(
        &format!("{}%", state.battery_pct),
        bat_r,
        10.5,
        TextWeight::SemiBold,
        TextAlign::Right,
        if state.battery_charging { p.accent_green } else { p.text_primary },
    );
    rx = bat_r.x - 10.0;

    let sys_r = RectF::new(rx - 104.0, 0.0, 104.0, h);
    c.draw_text(
        &format!("CPU {}% · RAM {}%", state.cpu_pct, state.ram_pct),
        sys_r,
        10.0,
        TextWeight::Medium,
        TextAlign::Right,
        p.text_secondary,
    );
    rx = sys_r.x - 10.0;

    let guard_r = RectF::new(rx - 62.0, 3.0, 62.0, h - 6.0);
    draw_colored_pill(
        c,
        hits,
        guard_r,
        if state.guard.blocker.enabled { "Guard ON" } else { "Guard" },
        None,
        if state.guard.blocker.enabled { p.accent_green.with_alpha(0.22) } else { p.card_bg },
        if state.guard.blocker.enabled { p.accent_green } else { p.text_muted },
        UiAction::SelectPage(notch_core::settings::NotchPage::Focus),
    );
}

/// Merender Fullscreen Launchpad ala macOS (`MacBookNotchV2Launchpad`) dengan pencarian ketik-langsung & ikon asli.
pub fn render_launchpad_window(
    c: &Canvas<'_>,
    w: f32,
    _h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    c.clear_color(Rgba::from_hex(0x06070B, 0.90));

    // Kotak pencarian di tengah atas
    let sw = 320.0_f32.min(w - 60.0);
    let search_r = RectF::new((w - sw) * 0.5, 48.0, sw, 38.0);
    c.fill_rounded_rect(search_r, 14.0, Rgba::from_hex(0x161822, 0.95));
    c.stroke_rounded_rect(search_r, 14.0, 1.1, p.accent_blue.with_alpha(0.65));
    let query_txt = if state.launchpad_query.is_empty() {
        "Cari aplikasi Launchpad... (Esc untuk tutup)".to_string()
    } else {
        format!("{}|", state.launchpad_query)
    };
    c.draw_text(
        &query_txt,
        RectF::new(search_r.x + 14.0, search_r.y, search_r.w - 28.0, search_r.h),
        12.5,
        TextWeight::Medium,
        TextAlign::Left,
        if state.launchpad_query.is_empty() { p.text_muted } else { p.text_primary },
    );

    draw_colored_pill(
        c,
        hits,
        RectF::new(w - 110.0, 48.0, 76.0, 34.0),
        "Tutup",
        None,
        p.card_bg,
        p.text_secondary,
        UiAction::ToggleLaunchpad,
    );

    let indices = state.filtered_launchpad_indices();
    let cols = 6usize;
    let grid_w = (w - 140.0).clamp(480.0, 920.0);
    let gx = (w - grid_w) * 0.5;
    let gy = 114.0;
    let cell_w = grid_w / (cols as f32);
    let cell_h = 104.0;
    const COLORS: [u32; 6] = [0x0A84FF, 0x30D158, 0xFF9F0A, 0xBF5AF2, 0x64D2FF, 0xFF453A];

    for (pos, &app_idx) in indices.iter().take(24).enumerate() {
        let Some(app) = state.launcher_apps.get(app_idx) else {
            continue;
        };
        let col = (pos % cols) as f32;
        let row = (pos / cols) as f32;
        let cell = RectF::new(gx + col * cell_w, gy + row * cell_h, cell_w - 8.0, cell_h - 8.0);
        let selected = pos == state.launchpad_selected;
        if selected {
            c.fill_rounded_rect(cell, 16.0, p.accent_blue.with_alpha(0.22));
            c.stroke_rounded_rect(cell, 16.0, 1.0, p.accent_blue.with_alpha(0.6));
        }

        let icon_r = RectF::new(cell.center_x() - 26.0, cell.y + 10.0, 52.0, 52.0);
        if let Some(bmp) = &app.icon {
            c.fill_rounded_rect(icon_r, 14.0, Rgba::from_hex(0x181A22, 0.90));
            let _ = c.draw_bgra_bitmap(bmp, icon_r.inset(7.0), 8.0);
        } else {
            c.fill_rounded_rect(icon_r, 14.0, Rgba::from_hex(COLORS[pos % COLORS.len()], 0.90));
            let init: String = app.name.chars().filter(|ch| ch.is_alphanumeric()).take(2).collect::<String>().to_uppercase();
            c.draw_text(&init, icon_r, 16.0, TextWeight::Bold, TextAlign::Center, Rgba::from_hex(0xFFFFFF, 1.0));
        }

        c.draw_text(
            &app.name,
            RectF::new(cell.x + 4.0, icon_r.bottom() + 6.0, cell.w - 8.0, 18.0),
            11.0,
            TextWeight::Medium,
            TextAlign::Center,
            p.text_primary,
        );
        hits.push(cell, UiAction::LaunchpadActivate(app_idx));
    }
}

/// Merender overlay pemilih wilayah Screen Snip + WinRT OCR (`MacBookNotchV2Snip`).
#[allow(clippy::too_many_arguments)]
pub fn render_snip_overlay(
    c: &Canvas<'_>,
    w_dip: f32,
    h_dip: f32,
    screen_w: u32,
    screen_h: u32,
    screen_bgra: &[u8],
    selection_dip: Option<RectF>,
    p: &ThemePalette,
) {
    let full = RectF::new(0.0, 0.0, w_dip, h_dip);
    if !c.draw_raw_bgra_clipped(screen_w, screen_h, screen_bgra, full, 0.0) {
        c.clear_color(Rgba::from_hex(0x0E1117, 1.0));
    }
    let veil = Rgba::from_hex(0x000000, 0.54);
    if let Some(sel) = selection_dip {
        // 4 panel gelap di luar kotak pilihan sehingga area pilihan tetap cerah 100%
        if sel.y > 0.0 {
            c.fill_rounded_rect(RectF::new(0.0, 0.0, w_dip, sel.y), 0.0, veil);
        }
        if sel.bottom() < h_dip {
            c.fill_rounded_rect(RectF::new(0.0, sel.bottom(), w_dip, h_dip - sel.bottom()), 0.0, veil);
        }
        if sel.x > 0.0 {
            c.fill_rounded_rect(RectF::new(0.0, sel.y, sel.x, sel.h), 0.0, veil);
        }
        if sel.right() < w_dip {
            c.fill_rounded_rect(RectF::new(sel.right(), sel.y, w_dip - sel.right(), sel.h), 0.0, veil);
        }
        c.stroke_rounded_rect(sel, 2.0, 2.0, p.accent_blue);
        let badge = RectF::new(sel.x, (sel.y - 26.0).max(8.0), 116.0, 22.0);
        c.fill_rounded_rect(badge, 8.0, Rgba::from_hex(0x0A0B0F, 0.92));
        c.draw_text(
            &format!("{} × {} dip", sel.w.round() as i32, sel.h.round() as i32),
            badge,
            10.5,
            TextWeight::SemiBold,
            TextAlign::Center,
            p.text_primary,
        );
    } else {
        c.fill_rounded_rect(full, 0.0, veil);
    }

    // Banner petunjuk atas
    let hint = RectF::new((w_dip - 360.0) * 0.5, 22.0, 360.0, 32.0);
    c.fill_rounded_rect(hint, 14.0, Rgba::from_hex(0x0A0B0F, 0.92));
    c.stroke_rounded_rect(hint, 14.0, 1.0, p.accent_blue.with_alpha(0.55));
    c.draw_text(
        "Tarik area layar untuk Snip + WinRT OCR · Esc untuk batal",
        hint,
        11.0,
        TextWeight::SemiBold,
        TextAlign::Center,
        p.text_primary,
    );
}

/// Merender overlay Color Picker Loupe 9×9 piksel ala Aya (`MacBookNotchV2ColorPick`).
#[allow(clippy::too_many_arguments)]
pub fn render_color_loupe_overlay(
    c: &Canvas<'_>,
    w_dip: f32,
    h_dip: f32,
    scale: f32,
    screen_w: u32,
    screen_h: u32,
    screen_bgra: &[u8],
    cursor_x_dip: f32,
    cursor_y_dip: f32,
    p: &ThemePalette,
) -> (String, u8, u8, u8) {
    let full = RectF::new(0.0, 0.0, w_dip, h_dip);
    if !c.draw_raw_bgra_clipped(screen_w, screen_h, screen_bgra, full, 0.0) {
        c.clear_color(Rgba::from_hex(0x0E1117, 1.0));
    }

    let px_x = ((cursor_x_dip * scale).round() as i32).clamp(0, screen_w.saturating_sub(1) as i32);
    let px_y = ((cursor_y_dip * scale).round() as i32).clamp(0, screen_h.saturating_sub(1) as i32);

    let read_px = |x: i32, y: i32| -> (u8, u8, u8) {
        let cx = x.clamp(0, screen_w.saturating_sub(1) as i32) as usize;
        let cy = y.clamp(0, screen_h.saturating_sub(1) as i32) as usize;
        let idx = (cy * (screen_w as usize) + cx) * 4;
        if idx + 2 < screen_bgra.len() {
            (screen_bgra[idx + 2], screen_bgra[idx + 1], screen_bgra[idx])
        } else {
            (10, 132, 255)
        }
    };

    let (cr, cg, cb) = read_px(px_x, px_y);
    let hex = format!("#{cr:02X}{cg:02X}{cb:02X}");
    let hsl = format_hsl_from_rgb(cr, cg, cb);

    // Posisi kartu Loupe 9x9 di kanan-bawah kursor (otomatis balik bila dekat tepi)
    let card_w = 166.0;
    let card_h = 192.0;
    let lx = if cursor_x_dip + 22.0 + card_w < w_dip {
        cursor_x_dip + 22.0
    } else {
        (cursor_x_dip - card_w - 22.0).max(8.0)
    };
    let ly = if cursor_y_dip + 22.0 + card_h < h_dip {
        cursor_y_dip + 22.0
    } else {
        (cursor_y_dip - card_h - 22.0).max(8.0)
    };
    let card = RectF::new(lx, ly, card_w, card_h);
    c.fill_rounded_rect(card, 16.0, Rgba::from_hex(0x0B0C10, 0.95));
    c.stroke_rounded_rect(card, 16.0, 1.1, Rgba::from_hex(0xFFFFFF, 0.18));

    // Kisi 9x9 piksel diperbesar 13x13 dip per piksel
    let cell = 13.0;
    let grid_sz = cell * 9.0;
    let gx = card.center_x() - grid_sz * 0.5;
    let gy = card.y + 10.0;
    for dy in -4..=4_i32 {
        for dx in -4..=4_i32 {
            let (r, g, b) = read_px(px_x + dx, px_y + dy);
            let cell_r = RectF::new(
                gx + ((dx + 4) as f32) * cell,
                gy + ((dy + 4) as f32) * cell,
                cell - 0.5,
                cell - 0.5,
            );
            let px_hex = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
            c.fill_rounded_rect(cell_r, 1.0, Rgba::from_hex(px_hex, 1.0));
        }
    }
    let center_cell = RectF::new(gx + 4.0 * cell, gy + 4.0 * cell, cell, cell);
    c.stroke_rounded_rect(center_cell, 2.0, 1.8, Rgba::from_hex(0xFFFFFF, 1.0));

    // Swatch + HEX + RGB/HSL
    let sy = gy + grid_sz + 8.0;
    let sw_r = RectF::new(card.x + 12.0, sy + 2.0, 28.0, 28.0);
    let sw_hex = (u32::from(cr) << 16) | (u32::from(cg) << 8) | u32::from(cb);
    c.fill_rounded_rect(sw_r, 8.0, Rgba::from_hex(sw_hex, 1.0));
    c.stroke_rounded_rect(sw_r, 8.0, 1.0, Rgba::from_hex(0xFFFFFF, 0.35));
    c.draw_text_top(
        &hex,
        RectF::new(sw_r.right() + 8.0, sy, card.w - 56.0, 16.0),
        12.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        &format!("rgb({cr},{cg},{cb})"),
        RectF::new(sw_r.right() + 8.0, sy + 16.0, card.w - 56.0, 14.0),
        9.2,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        &hsl,
        RectF::new(card.x + 12.0, sy + 34.0, card.w - 24.0, 14.0),
        9.0,
        TextWeight::Medium,
        TextAlign::Center,
        p.text_muted,
    );

    (hex, cr, cg, cb)
}

/// Merender popup macOS Control Center Flyout (`MacBookNotchV2CCFlyout`) di kanan atas di bawah Top Bar.
pub fn render_cc_flyout_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(4.0, 4.0, (w - 8.0).max(260.0), (h - 8.0).max(280.0));
    c.fill_rounded_rect(shell, 20.0, Rgba::from_hex(0x0D0F16, 0.96));
    c.stroke_rounded_rect(shell, 20.0, 1.0, Rgba::from_hex(0xFFFFFF, 0.16));

    let inner = shell.inset(12.0);
    let mut y = inner.y;
    c.draw_text_top(
        "Control Center Windows",
        RectF::new(inner.x, y, inner.w - 28.0, 18.0),
        12.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 22.0, y - 2.0, 22.0, 20.0),
        "×",
        None,
        p.card_bg,
        p.text_muted,
        UiAction::ToggleControlCenterFlyout,
    );
    y += 24.0;

    // 2x2 Konektivitas & Mode Cepat (Wi-Fi, Bluetooth, Night Light, Mode Senyap)
    let gap = 6.0;
    let tw = (inner.w - gap) * 0.5;
    let th = 34.0;
    let tiles = [
        ("Wi-Fi", "Pengaturan", p.accent_blue, false, UiAction::ControlCenterOpenWifi),
        ("Bluetooth", "Perangkat", p.accent_blue, false, UiAction::ControlCenterOpenBluetooth),
        ("Night Light", "Layar Hangat", p.accent_amber, false, UiAction::ControlCenterNightLight),
        (
            "Mode Senyap",
            if state.quiet_mode { "Aktif" } else { "Mati" },
            p.accent_green,
            state.quiet_mode,
            UiAction::ToggleQuietMode,
        ),
    ];
    for (i, (title, sub, acc, on, act)) in tiles.into_iter().enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let r = RectF::new(inner.x + col * (tw + gap), y + row * (th + gap), tw, th);
        c.fill_rounded_rect(
            r,
            11.0,
            if on { acc.with_alpha(0.24) } else { p.card_bg },
        );
        c.stroke_rounded_rect(
            r,
            11.0,
            0.8,
            if on { acc } else { Rgba::from_hex(0xFFFFFF, 0.10) },
        );
        c.draw_text_top(
            title,
            RectF::new(r.x + 10.0, r.y + 4.0, r.w - 20.0, 14.0),
            10.5,
            TextWeight::Bold,
            TextAlign::Left,
            if on { acc } else { p.text_primary },
        );
        c.draw_text_top(
            sub,
            RectF::new(r.x + 10.0, r.y + 18.0, r.w - 20.0, 12.0),
            8.8,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
        hits.push(r, act);
    }
    y += th * 2.0 + gap * 2.0 + 4.0;

    // Slider Volume WASAPI interaktif (klik titik mana saja 0..100%)
    draw_cc_slider(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 42.0),
        "Suara (WASAPI)",
        state.master_volume_pct,
        p.accent_blue,
        p,
        UiAction::ControlCenterSetVolumePct,
    );
    y += 48.0;

    // Slider Kecerahan WMI interaktif (klik titik mana saja 10..100%)
    draw_cc_slider(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 42.0),
        "Kecerahan Layar",
        state.brightness_pct,
        p.accent_amber,
        p,
        UiAction::ControlCenterSetBrightnessPct,
    );
    y += 50.0;

    // Proyeksi Multi-Layar (DisplaySwitch)
    c.draw_text_top(
        "Proyeksi Layar",
        RectF::new(inner.x, y, inner.w, 14.0),
        9.8,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    y += 17.0;
    let pw = (inner.w - gap * 3.0) / 4.0;
    for (i, mode) in DisplayProjectionMode::ALL.into_iter().enumerate() {
        let active = state.settings.display_projection == mode;
        draw_colored_pill(
            c,
            hits,
            RectF::new(inner.x + (i as f32) * (pw + gap), y, pw, 24.0),
            mode.label_id(),
            None,
            if active { p.accent_blue } else { p.card_bg },
            if active { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
            UiAction::ControlCenterSetProjection(mode),
        );
    }
    y += 32.0;

    // Baris Daya & Launchpad
    let bw = (inner.w - gap * 3.0) / 4.0;
    let power = [
        ("Kunci", p.card_hover_bg, p.text_primary, UiAction::ControlCenterLockPc),
        ("Tidur", p.card_hover_bg, p.accent_amber, UiAction::ControlCenterSleepPc),
        ("Restart", p.accent_red.with_alpha(0.22), p.accent_red, UiAction::ControlCenterRestartPc),
        ("App", p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::ToggleLaunchpad),
    ];
    for (i, (lbl, bg, fg, act)) in power.into_iter().enumerate() {
        draw_colored_pill(
            c,
            hits,
            RectF::new(inner.x + (i as f32) * (bw + gap), y, bw, 26.0),
            lbl,
            None,
            bg,
            fg,
            act,
        );
    }

    shell
}

#[allow(clippy::too_many_arguments)]
fn draw_cc_slider(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    r: RectF,
    label: &str,
    pct: u8,
    accent: Rgba,
    p: &ThemePalette,
    make_action: fn(u8) -> UiAction,
) {
    c.fill_rounded_rect(r, 11.0, p.card_bg);
    c.draw_text_top(
        label,
        RectF::new(r.x + 10.0, r.y + 5.0, r.w - 60.0, 14.0),
        10.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        &format!("{pct}%"),
        RectF::new(r.right() - 48.0, r.y + 5.0, 38.0, 14.0),
        10.0,
        TextWeight::Bold,
        TextAlign::Right,
        p.text_primary,
    );
    let track = RectF::new(r.x + 10.0, r.y + 23.0, r.w - 20.0, 10.0);
    let frac = f32::from(pct) / 100.0;
    draw_progress_bar(c, track, frac, Rgba::from_hex(0xFFFFFF, 0.14), accent);
    let knob_x = (track.x + track.w * frac).clamp(track.x + 5.0, track.right() - 5.0);
    c.fill_circle(knob_x, track.center_y(), 5.5, Rgba::from_hex(0xFFFFFF, 0.98));
    let seg_w = track.w / 10.0;
    for i in 0..10u8 {
        let val = (i + 1) * 10;
        hits.push(
            RectF::new(track.x + f32::from(i) * seg_w, track.y - 4.0, seg_w, track.h + 8.0),
            make_action(val),
        );
    }
}

/// Merender popup Stack macOS di atas Dock (Downloads Terbaru atau Recycle Bin interaktif).
pub fn render_dock_stack_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    kind: DockStackKind,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(4.0, 4.0, (w - 8.0).max(200.0), (h - 8.0).max(120.0));
    c.fill_rounded_rect(shell, 18.0, Rgba::from_hex(0x0D0F16, 0.96));
    c.stroke_rounded_rect(shell, 18.0, 1.0, Rgba::from_hex(0xFFFFFF, 0.16));

    let inner = shell.inset(12.0);
    match kind {
        DockStackKind::Downloads => {
            c.draw_text_top(
                &format!("Tumpukan Unduhan ({})", state.dock_downloads_entries.len()),
                RectF::new(inner.x, inner.y, inner.w - 24.0, 18.0),
                11.8,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_blue,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.right() - 20.0, inner.y - 1.0, 20.0, 20.0),
                "×",
                None,
                p.card_bg,
                p.text_muted,
                UiAction::DockCloseStack,
            );
            let mut ry = inner.y + 24.0;
            if state.dock_downloads_entries.is_empty() {
                c.draw_text(
                    "Folder Downloads kosong",
                    RectF::new(inner.x, ry, inner.w, 80.0),
                    10.5,
                    TextWeight::Medium,
                    TextAlign::Center,
                    p.text_muted,
                );
            } else {
                for (idx, ent) in state.dock_downloads_entries.iter().take(5).enumerate() {
                    let row = RectF::new(inner.x, ry, inner.w, 25.0);
                    c.fill_rounded_rect(row, 8.0, p.card_bg);
                    let short: String = ent.name.chars().take(24).collect();
                    c.draw_text(
                        &short,
                        RectF::new(row.x + 8.0, row.y, row.w - 64.0, row.h),
                        10.0,
                        TextWeight::Medium,
                        TextAlign::Left,
                        p.text_primary,
                    );
                    c.draw_text(
                        &format_bytes_short(ent.size_bytes),
                        RectF::new(row.right() - 56.0, row.y, 48.0, row.h),
                        9.2,
                        TextWeight::Regular,
                        TextAlign::Right,
                        p.text_muted,
                    );
                    hits.push(row, UiAction::DockOpenDownloadEntry(idx));
                    ry += 28.0;
                }
            }
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x, inner.bottom() - 25.0, inner.w, 25.0),
                "Buka Folder Downloads",
                None,
                p.accent_blue,
                Rgba::from_hex(0xFFFFFF, 1.0),
                UiAction::OpenDownloadsFolder,
            );
        }
        DockStackKind::RecycleBin => {
            c.draw_text_top(
                "Recycle Bin Windows",
                RectF::new(inner.x, inner.y, inner.w - 24.0, 18.0),
                12.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_amber,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.right() - 20.0, inner.y - 1.0, 20.0, 20.0),
                "×",
                None,
                p.card_bg,
                p.text_muted,
                UiAction::DockCloseStack,
            );
            c.draw_text_top(
                &format!("{} item tersimpan", state.recycle_bin_stats.item_count),
                RectF::new(inner.x, inner.y + 30.0, inner.w, 22.0),
                15.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.text_primary,
            );
            c.draw_text_top(
                &format!("Total ukuran: {}", format_bytes_short(state.recycle_bin_stats.total_bytes)),
                RectF::new(inner.x, inner.y + 56.0, inner.w, 16.0),
                10.5,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
            let bw = (inner.w - 8.0) * 0.5;
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x, inner.bottom() - 28.0, bw, 28.0),
                "Buka Folder",
                None,
                p.card_hover_bg,
                p.text_primary,
                UiAction::OpenRecycleBin,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + bw + 8.0, inner.bottom() - 28.0, bw, 28.0),
                "Kosongkan",
                None,
                p.accent_red.with_alpha(0.24),
                p.accent_red,
                UiAction::DockEmptyRecycleBin,
            );
        }
    }
    shell
}

/// Merender bingkai gelap kaca untuk Live Window Preview (`DwmRegisterThumbnail`) di atas ikon Dock aktif.
pub fn render_dock_preview_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    item_idx: usize,
    title: &str,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> (RectF, RectF) {
    c.clear_transparent();
    let shell = RectF::new(4.0, 4.0, (w - 8.0).max(160.0), (h - 8.0).max(110.0));
    c.fill_rounded_rect(shell, 14.0, Rgba::from_hex(0x0B0D13, 0.95));
    c.stroke_rounded_rect(shell, 14.0, 1.0, Rgba::from_hex(0xFFFFFF, 0.18));

    let head = RectF::new(shell.x + 10.0, shell.y + 6.0, shell.w - 42.0, 20.0);
    let short: String = title.chars().take(24).collect();
    c.draw_text(&short, head, 10.5, TextWeight::SemiBold, TextAlign::Left, p.text_primary);
    draw_colored_pill(
        c,
        hits,
        RectF::new(shell.right() - 26.0, shell.y + 6.0, 18.0, 18.0),
        "×",
        None,
        p.accent_red.with_alpha(0.24),
        p.accent_red,
        UiAction::DockCloseItem(item_idx),
    );
    let thumb_rect = RectF::new(shell.x + 8.0, shell.y + 30.0, shell.w - 16.0, shell.h - 38.0);
    c.fill_rounded_rect(thumb_rect, 8.0, Rgba::from_hex(0x141722, 0.90));
    hits.push(thumb_rect, UiAction::DockActivateItem(item_idx));
    (shell, thumb_rect)
}

/// Merender satu kartu Desktop Widget independen (10 jenis: Jam, Salat, Musik, Air, Tugas, Streak+Guard, Sistem, Agenda, Catatan, Galeri Foto).
pub fn render_multi_widget_window(
    c: &Canvas<'_>,
    w: f32,
    h: f32,
    inst: &DesktopWidgetInstance,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) -> RectF {
    c.clear_transparent();
    let shell = RectF::new(4.0, 4.0, (w - 8.0).max(150.0), (h - 8.0).max(96.0));
    c.fill_rounded_rect(shell, 20.0, p.shell_bg.with_alpha(0.94));
    c.stroke_rounded_rect(shell, 20.0, 1.0, Rgba::from_hex(0xFFFFFF, 0.14));

    let inner = shell.inset(11.0);
    // Header konsisten: Judul Widget di kiri + tombol Ukuran [S/M/L] + [×] di kanan
    c.draw_text_top(
        inst.kind.label_id(),
        RectF::new(inner.x, inner.y, (inner.w - 48.0).max(60.0), 15.0),
        10.2,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_secondary,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 44.0, inner.y - 2.0, 20.0, 18.0),
        inst.size.short_label(),
        None,
        p.card_bg,
        p.accent_blue,
        UiAction::WidgetCycleSizeId(inst.id),
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 20.0, inner.y - 2.0, 20.0, 18.0),
        "×",
        None,
        p.card_bg,
        p.text_muted,
        UiAction::WidgetRemoveId(inst.id),
    );

    let body = RectF::new(inner.x, inner.y + 20.0, inner.w, (inner.h - 20.0).max(48.0));
    match inst.kind {
        DesktopWidgetKind::Clock => {
            c.draw_text_top(
                &state.live_clock,
                RectF::new(body.x, body.y, body.w, 34.0),
                28.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.text_primary,
            );
            c.draw_text_top(
                &format!("{} · {}°C {}", state.live_date, state.weather_temp_c, state.weather_desc),
                RectF::new(body.x, body.y + 36.0, body.w, 16.0),
                10.0,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
            c.draw_text_top(
                &format!("Salat: {}", state.next_prayer),
                RectF::new(body.x, body.bottom() - 16.0, body.w, 15.0),
                10.0,
                TextWeight::SemiBold,
                TextAlign::Left,
                p.accent_green,
            );
        }
        DesktopWidgetKind::Prayer => {
            c.draw_text_top(
                &state.next_prayer,
                RectF::new(body.x, body.y, body.w, 22.0),
                15.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_green,
            );
            let s = &state.prayer_schedule;
            let row1 = format!(
                "Subuh {} · Dzuhur {} · Ashar {}",
                format_hm(s.subuh_min),
                format_hm(s.dzuhur_min),
                format_hm(s.ashar_min)
            );
            let row2 = format!(
                "Maghrib {} · Isya {}",
                format_hm(s.maghrib_min),
                format_hm(s.isya_min)
            );
            c.draw_text_top(&row1, RectF::new(body.x, body.y + 28.0, body.w, 15.0), 9.4, TextWeight::Medium, TextAlign::Left, p.text_primary);
            c.draw_text_top(&row2, RectF::new(body.x, body.y + 46.0, body.w, 15.0), 9.4, TextWeight::Medium, TextAlign::Left, p.text_secondary);
        }
        DesktopWidgetKind::Music => {
            let art_sz = (body.h - 28.0).clamp(32.0, 48.0);
            let art = RectF::new(body.x, body.y + 2.0, art_sz, art_sz);
            if !state.media_art.as_ref().is_some_and(|b| c.draw_bgra_bitmap(b, art, 10.0)) {
                c.fill_rounded_rect(art, 10.0, p.accent_blue.with_alpha(0.24));
                draw_icon(c, IconKind::Music, art.inset(10.0), p.accent_blue);
            }
            let tx = art.right() + 8.0;
            let tw = (body.right() - tx).max(60.0);
            c.draw_text_top(&state.music_title, RectF::new(tx, body.y + 2.0, tw, 17.0), 11.0, TextWeight::Bold, TextAlign::Left, p.text_primary);
            c.draw_text_top(&state.music_artist, RectF::new(tx, body.y + 20.0, tw, 15.0), 9.5, TextWeight::Regular, TextAlign::Left, p.text_secondary);
            let by = body.bottom() - 22.0;
            let bw = (body.w - 10.0) / 3.0;
            draw_colored_pill(c, hits, RectF::new(body.x, by, bw, 22.0), "‹‹", None, p.card_bg, p.text_primary, UiAction::MediaPrev);
            draw_colored_pill(c, hits, RectF::new(body.x + bw + 5.0, by, bw, 22.0), if state.music_playing { "Jeda" } else { "Putar" }, None, p.accent_blue, Rgba::from_hex(0xFFFFFF, 1.0), UiAction::MediaTogglePlay);
            draw_colored_pill(c, hits, RectF::new(body.x + (bw + 5.0) * 2.0, by, bw, 22.0), "››", None, p.card_bg, p.text_primary, UiAction::MediaNext);
        }
        DesktopWidgetKind::Water => {
            let pct = state.wellness.water_pct();
            c.draw_text_top(
                &format!("{} ml ({pct}%)", state.wellness.water_ml_today),
                RectF::new(body.x, body.y, body.w, 24.0),
                17.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_blue,
            );
            draw_progress_bar(
                c,
                RectF::new(body.x, body.y + 30.0, body.w, 8.0),
                f32::from(pct) / 100.0,
                Rgba::from_hex(0xFFFFFF, 0.14),
                p.accent_blue,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(body.x, body.bottom() - 24.0, body.w, 24.0),
                "+ 250 ml Air Minum",
                None,
                p.accent_blue,
                Rgba::from_hex(0xFFFFFF, 1.0),
                UiAction::WaterAdd250,
            );
        }
        DesktopWidgetKind::Tasks => {
            let tasks = state
                .notes
                .active_note()
                .map(|n| n.tasks.as_slice())
                .unwrap_or(&[]);
            if tasks.is_empty() {
                c.draw_text("Belum ada tugas hari ini", body, 10.5, TextWeight::Medium, TextAlign::Center, p.text_muted);
            } else {
                for (i, tsk) in tasks.iter().take(3).enumerate() {
                    let ry = body.y + (i as f32) * 24.0;
                    let rr = RectF::new(body.x, ry, body.w, 21.0);
                    c.fill_rounded_rect(rr, 7.0, p.card_bg);
                    let mark = if tsk.done { "✓ " } else { "○ " };
                    c.draw_text(
                        &format!("{mark}{}", tsk.text),
                        RectF::new(rr.x + 8.0, rr.y, rr.w - 16.0, rr.h),
                        10.0,
                        TextWeight::Medium,
                        TextAlign::Left,
                        if tsk.done { p.accent_green } else { p.text_primary },
                    );
                    hits.push(rr, UiAction::NoteToggleTask(i));
                }
            }
        }
        DesktopWidgetKind::StreakGuard => {
            c.draw_text_top(
                &format!("{} Hari Bersih", state.streak_days),
                RectF::new(body.x, body.y, body.w, 24.0),
                17.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.accent_amber,
            );
            c.draw_text_top(
                &format!(
                    "Anti-Porn 18+: {} · {} situs",
                    if state.guard.blocker.enabled && state.guard.blocker.default_list { "AKTIF" } else { "MATI" },
                    state.guard.effective_domains().len()
                ),
                RectF::new(body.x, body.y + 28.0, body.w, 16.0),
                9.8,
                TextWeight::SemiBold,
                TextAlign::Left,
                p.accent_green,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(body.x, body.bottom() - 22.0, body.w, 22.0),
                "Check-in Harian",
                None,
                Rgba::from_hex(0x4E320D, 1.0),
                p.accent_amber,
                UiAction::StreakCheckIn,
            );
        }
        DesktopWidgetKind::System => {
            c.draw_text_top(
                &format!("CPU {}%  ·  RAM {}%  ·  Bat {}%", state.cpu_pct, state.ram_pct, state.battery_pct),
                RectF::new(body.x, body.y + 2.0, body.w, 18.0),
                11.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.text_primary,
            );
            draw_progress_bar(c, RectF::new(body.x, body.y + 24.0, body.w, 6.0), f32::from(state.cpu_pct) / 100.0, Rgba::from_hex(0xFFFFFF, 0.14), p.accent_blue);
            draw_progress_bar(c, RectF::new(body.x, body.y + 35.0, body.w, 6.0), f32::from(state.ram_pct) / 100.0, Rgba::from_hex(0xFFFFFF, 0.14), p.accent_green);
            c.draw_text_top(
                &format!("Token AI: {}k (~${:.2})", state.ai_tokens_today / 1000, state.ai_est_cost_usd),
                RectF::new(body.x, body.bottom() - 18.0, body.w, 16.0),
                10.0,
                TextWeight::SemiBold,
                TextAlign::Left,
                p.accent_amber,
            );
        }
        DesktopWidgetKind::Calendar => {
            c.draw_text_top(&state.live_date, RectF::new(body.x, body.y, body.w, 20.0), 14.0, TextWeight::Bold, TextAlign::Left, p.accent_blue);
            let ev_line = state
                .calendar_events
                .first()
                .map(|e| format!("{} {}", e.time_hm.as_deref().unwrap_or(""), e.summary))
                .unwrap_or_else(|| "Tidak ada jadwal .ics dekat".into());
            c.draw_text_top(&ev_line, RectF::new(body.x, body.y + 26.0, body.w, 18.0), 10.2, TextWeight::Medium, TextAlign::Left, p.text_primary);
            c.draw_text_top(&state.next_holiday, RectF::new(body.x, body.bottom() - 16.0, body.w, 15.0), 9.4, TextWeight::Regular, TextAlign::Left, p.accent_amber);
        }
        DesktopWidgetKind::Notes => {
            let (title, text) = state
                .notes
                .active_note()
                .map(|n| (n.title.as_str(), n.body.as_str()))
                .unwrap_or(("Catatan Cepat", "Klik di Notch untuk menambah catatan."));
            c.draw_text_top(title, RectF::new(body.x, body.y, body.w, 16.0), 11.0, TextWeight::Bold, TextAlign::Left, p.accent_amber);
            c.draw_text_top(text, RectF::new(body.x, body.y + 19.0, body.w, (body.h - 42.0).max(24.0)), 9.8, TextWeight::Regular, TextAlign::Left, p.text_primary);
            draw_colored_pill(c, hits, RectF::new(body.x, body.bottom() - 20.0, body.w, 20.0), "Catatan Berikutnya", None, p.card_bg, p.text_secondary, UiAction::NoteCycleActive);
        }
        DesktopWidgetKind::PhotoGallery => {
            if let Some(bmp) = &state.widget_photo {
                let _ = c.draw_bgra_bitmap(bmp, body, 12.0);
                let cap = RectF::new(body.x + 6.0, body.bottom() - 20.0, body.w - 12.0, 16.0);
                c.fill_rounded_rect(cap, 6.0, Rgba::from_hex(0x000000, 0.58));
                c.draw_text("Foto Terbaru · Pictures", cap, 9.0, TextWeight::Medium, TextAlign::Center, Rgba::from_hex(0xFFFFFF, 0.95));
            } else {
                c.fill_rounded_rect(body, 12.0, p.card_bg);
                c.draw_text("Tambahkan foto ke folder Pictures", body, 10.0, TextWeight::Medium, TextAlign::Center, p.text_muted);
            }
        }
    }
    shell
}
