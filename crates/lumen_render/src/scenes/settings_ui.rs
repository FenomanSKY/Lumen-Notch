// [Diubah oleh Gemini - 2026-12-12] Jendela Settings native 2-kolom 7-tab (+ kontrol Bloom Tepi Notif warna aplikasi + efek hover global + 4-tab Focus Guard + 5 gaya UI notif)

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use crate::scenes::notch_idle::render_idle_with_y_offset;
use crate::widgets::{draw_card, draw_colored_pill, draw_ios_toggle, HitMap};
use lumen_core::calendar_id::format_bytes_short;
use lumen_core::dock::{DesktopWidgetKind, DisplayProjectionMode};
use lumen_core::guard::{default_domains, default_keywords, GuardEntryKind, StrictMode};
use lumen_core::i18n::{material_label, shape_label, t, TextKey};
use lumen_core::layout::{solve_settings_layout, RectF};
use lumen_core::navigation::{SettingsInlineFocus, ShellState, UiAction};
use lumen_core::settings::{
    Language, NavBarStyle, NotchShape, NotifUiStyle, SurfaceMaterial, ThemeMode,
};
use lumen_core::theme::{Rgba, ThemePalette};

pub fn render_settings_window(
    c: &Canvas<'_>,
    width: f32,
    height: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    hits.set_hover_state(state.hovered_action, state.hover_anim_t);
    let win_bg = match state.settings.theme {
        ThemeMode::Dark => Rgba::from_hex(0x0B0C10, 1.0),
        ThemeMode::Light => Rgba::from_hex(0xF1F4F8, 1.0),
    };
    c.clear_color(win_bg);
    let lang = state.settings.language;
    let layout = solve_settings_layout(width, height, 7);

    // Sidebar kiri datar bersih dengan ikon & sorotan biru ala Aya / macOS Settings
    draw_card(c, layout.sidebar, 16.0, p, false);
    c.draw_text_top(
        t(lang, TextKey::AppTitle),
        RectF::new(
            layout.sidebar.x + 14.0,
            layout.sidebar.y + 14.0,
            layout.sidebar.w - 28.0,
            22.0,
        ),
        14.0,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );

    let tabs: [(&str, IconKind); 7] = [
        ("Umum", IconKind::Settings),
        ("Tampilan", IconKind::Spark),
        ("Nook & Audio", IconKind::Home),
        ("Fokus & Guard", IconKind::Shield),
        ("Utilitas & AI", IconKind::Sliders),
        ("Dock & Pro", IconKind::Expand),
        ("Tentang", IconKind::Bell),
    ];
    for (idx, (&(label, icon), &item_r)) in tabs.iter().zip(layout.sidebar_items.iter()).enumerate() {
        let act = UiAction::SelectSettingsTab(idx);
        let active = state.settings_tab == idx;
        let hov = state.hovered_action == Some(act);
        draw_colored_pill(
            c,
            hits,
            item_r,
            label,
            Some(icon),
            if active {
                p.accent_blue
            } else if hov {
                p.card_hover_bg
            } else {
                Rgba::from_hex(0x000000, 0.0)
            },
            if active {
                Rgba::from_hex(0xFFFFFF, 1.0)
            } else {
                p.text_primary
            },
            act,
        );
    }

    // Banner pratinjau langsung kapsul OLED di kanan atas
    // Saat membuka Umum -> Notif & Gaya, pratinjau otomatis memperlihatkan gaya UI notif terpilih secara langsung!
    draw_card(c, layout.preview_banner, 16.0, p, false);
    let mut preview_state = state.clone();
    preview_state.drag.reset_home();
    if state.settings_tab == 0 && state.settings_general_subtab == 1 {
        preview_state.music_playing = false;
        preview_state.companion.trigger_windows_notif_with_brand(
            "WhatsApp",
            "5319275A.WhatsAppDesktop!App",
            "Rina",
            "Desain baru sudah selesai, silakan dicek!",
        );
        preview_state.companion.speech_spring.snap(1.0);
        preview_state.companion.speech_reveal = 1.0;
    }
    let preview_extra_y = if preview_state.settings.effective_shape() == NotchShape::Attached {
        layout.preview_banner.y + 1.0
    } else {
        layout.preview_banner.y + 16.0
    };
    let _ = render_idle_with_y_offset(
        c,
        layout.preview_banner.x * 2.0 + layout.preview_banner.w,
        &preview_state,
        p,
        preview_extra_y,
    );
    let hint_txt = if let Some(toast) = state.status_toast.as_deref() {
        toast.to_string()
    } else if state.settings_tab == 0 && state.settings_general_subtab == 1 {
        let bloom_desc = if state.settings.notif_edge_bloom_enabled {
            format!(
                "Bloom {} {}%",
                state.settings.notif_edge_bloom_mode.label_id(),
                state.settings.notif_edge_bloom_intensity
            )
        } else {
            "Bloom Mati".to_string()
        };
        format!(
            "Pratinjau '{}' · {} — {}",
            state.settings.notif_ui_style.label_id(),
            bloom_desc,
            state.settings.notif_ui_style.desc_id()
        )
    } else {
        t(lang, TextKey::ActionDragHint).to_string()
    };
    c.draw_text_top(
        &hint_txt,
        RectF::new(
            layout.preview_banner.x + 12.0,
            layout.preview_banner.bottom() - 24.0,
            layout.preview_banner.w - 24.0,
            18.0,
        ),
        10.5,
        TextWeight::Medium,
        TextAlign::Center,
        if state.status_toast.is_some() {
            p.accent_green
        } else {
            p.text_muted
        },
    );

    // Panel kontrol utama kanan bawah (7 tab berfungsi penuh!)
    draw_card(c, layout.body, 16.0, p, false);
    let inner = layout.body.inset(16.0);
    match state.settings_tab {
        0 => render_behavior_settings(c, inner, state, p, hits),
        2 => render_nook_nav_settings(c, inner, state, p, hits),
        3 => render_guard_settings(c, inner, state, p, hits),
        4 => render_utilities_ai_settings(c, inner, state, p, hits),
        5 => render_dock_pro_settings(c, inner, state, p, hits),
        6 => render_about_settings(c, inner, p),
        _ => render_appearance_settings(c, inner, state, p, hits),
    }
}

fn render_appearance_settings(
    c: &Canvas<'_>,
    inner: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let lang = state.settings.language;
    let gap = 6.0;
    let mut y = inner.y;

    // Baris 1: Bentuk Notch (5 pilihan)
    c.draw_text_top(
        t(lang, TextKey::SettingsShapeLabel),
        RectF::new(inner.x, y, inner.w, 18.0),
        12.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    y += 22.0;
    let bw5 = ((inner.w - gap * 4.0) / 5.0).max(48.0);
    for (i, &shape) in NotchShape::ALL.iter().enumerate() {
        let r = RectF::new(inner.x + (i as f32) * (bw5 + gap), y, bw5, 28.0);
        let act = UiAction::SetShape(shape);
        let active = state.settings.effective_shape() == shape;
        let hov = state.hovered_action == Some(act);
        draw_colored_pill(
            c,
            hits,
            r,
            shape_label(lang, shape),
            None,
            if active {
                p.accent_blue
            } else if hov {
                p.card_hover_bg
            } else {
                p.shell_bg.with_alpha(0.55)
            },
            if active {
                Rgba::from_hex(0xFFFFFF, 1.0)
            } else {
                p.text_primary
            },
            act,
        );
    }
    y += 38.0;

    // Baris 2: Material + Tema
    c.draw_text_top(
        t(lang, TextKey::SettingsMaterialLabel),
        RectF::new(inner.x, y, inner.w * 0.6, 18.0),
        12.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        t(lang, TextKey::SettingsThemeLabel),
        RectF::new(inner.x + inner.w * 0.62, y, inner.w * 0.38, 18.0),
        12.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    y += 22.0;
    let mat_w = ((inner.w * 0.58 - gap * 2.0) / 3.0).max(52.0);
    for (i, &mat) in SurfaceMaterial::ALL.iter().enumerate() {
        let r = RectF::new(inner.x + (i as f32) * (mat_w + gap), y, mat_w, 28.0);
        let act = UiAction::SetMaterial(mat);
        draw_option_pill(
            c,
            hits,
            r,
            material_label(lang, mat),
            state.settings.material == mat,
            state.hovered_action == Some(act),
            act,
            p,
        );
    }
    let th_x = inner.x + inner.w * 0.62;
    let th_w = ((inner.w * 0.38 - gap) * 0.5).max(48.0);
    for (i, (mode, key)) in [
        (ThemeMode::Dark, TextKey::ThemeDark),
        (ThemeMode::Light, TextKey::ThemeLight),
    ]
    .into_iter()
    .enumerate()
    {
        let r = RectF::new(th_x + (i as f32) * (th_w + gap), y, th_w, 28.0);
        let act = UiAction::SetTheme(mode);
        draw_option_pill(
            c,
            hits,
            r,
            t(lang, key),
            state.settings.theme == mode,
            state.hovered_action == Some(act),
            act,
            p,
        );
    }
    y += 40.0;

    // Baris 3: Gaya Navigasi Bawah & Mode Buka + Drag-Aside (akses 1-klik langsung dari Tampilan)
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Drag-Aside (tarik bebas lalu balik otomatis)",
        &format!("Jeda {}s", state.settings.drag_return_delay_ms / 1000),
        state.settings.drag_aside_enabled,
        UiAction::ToggleDragAside,
        Some(UiAction::CycleDragDelay),
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Buka hanya dengan klik (matikan untuk Hover + Sentuh)",
        if state.settings.click_to_open { "Klik" } else { "Hover & Sentuh" },
        state.settings.click_to_open,
        UiAction::ToggleClickToOpen,
        None,
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Bar Navigasi Ikon ala Aya (matikan untuk Titik Minimal)",
        match state.settings.nav_style {
            NavBarStyle::Icons => "Ikon",
            NavBarStyle::Dots => "Titik",
        },
        state.settings.nav_style == NavBarStyle::Icons,
        UiAction::ToggleNavStyle,
        None,
        p,
    );
    y += 38.0;

    // Baris 4: Bahasa (4 pilihan)
    c.draw_text_top(
        t(lang, TextKey::SettingsLanguageLabel),
        RectF::new(inner.x, y, inner.w, 18.0),
        12.0,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    y += 22.0;
    let bw4 = ((inner.w - gap * 3.0) / 4.0).max(60.0);
    for (i, &l) in Language::ALL.iter().enumerate() {
        let r = RectF::new(inner.x + (i as f32) * (bw4 + gap), y, bw4, 28.0);
        let act = UiAction::SetLanguage(l);
        draw_option_pill(
            c,
            hits,
            r,
            l.display_name(),
            state.settings.language == l,
            state.hovered_action == Some(act),
            act,
            p,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_option_pill(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    label: &str,
    active: bool,
    hovered: bool,
    action: UiAction,
    p: &ThemePalette,
) {
    let bg = if active {
        p.pill_active_bg
    } else if hovered {
        p.card_hover_bg
    } else {
        p.shell_bg.with_alpha(0.55)
    };
    let fg = if active {
        p.pill_active_fg
    } else {
        p.text_primary
    };
    draw_colored_pill(c, hits, rect, label, None, bg, fg, action);
}

fn render_behavior_settings(
    c: &Canvas<'_>,
    inner: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let mut y = inner.y;
    // Sub-tab bersih: [Interaksi & Sistem] | [Notif & 5 Gaya UI]
    let sub_w = ((inner.w - 8.0) * 0.5).max(120.0);
    for (idx, label) in ["Interaksi & Sistem", "Notif & 5 Gaya UI"]
        .into_iter()
        .enumerate()
    {
        let r = RectF::new(inner.x + (idx as f32) * (sub_w + 8.0), y, sub_w, 26.0);
        let act = UiAction::SettingsGeneralSubTab(idx);
        let active = state.settings_general_subtab == idx;
        draw_option_pill(
            c,
            hits,
            r,
            label,
            active,
            state.hovered_action == Some(act),
            act,
            p,
        );
    }
    y += 34.0;

    if state.settings_general_subtab == 1 {
        render_notif_style_settings(c, RectF::new(inner.x, y, inner.w, inner.bottom() - y), state, p, hits);
        return;
    }

    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Mode Drag-Aside (geser kapsul bebas tanpa buka menu)",
        &format!("Balik {}s", state.settings.drag_return_delay_ms / 1000),
        state.settings.drag_aside_enabled,
        UiAction::ToggleDragAside,
        Some(UiAction::CycleDragDelay),
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Buka hanya dengan klik (OFF = Hover 180ms & Sentuh langsung)",
        if state.settings.click_to_open { "Klik" } else { "Hover+Sentuh" },
        state.settings.click_to_open,
        UiAction::ToggleClickToOpen,
        None,
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Animasi Mata Companion Idle (kedip, lirik & fokus ketik)",
        if state.settings.show_idle_blink { "Aktif" } else { "Mati" },
        state.settings.show_idle_blink,
        UiAction::ToggleIdleCompanion,
        None,
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Animasi Pegas Cepat",
        if state.settings.fast_motion { "Cepat" } else { "Normal" },
        state.settings.fast_motion,
        UiAction::ToggleFastMotion,
        None,
        p,
    );
    y += 34.0;
    let auto_bloom_badge = if state.settings.idle_bloom_delay_secs == 0 {
        "Auto Off".to_string()
    } else {
        format!("Auto {}m", (state.settings.idle_bloom_delay_secs / 60).max(1))
    };
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Garis Cahaya Bloom Hijau (Ctrl+Shift+H · klik badge atur Auto-Idle)",
        &auto_bloom_badge,
        state.settings.hidden_to_line,
        UiAction::ToggleHideToLine,
        Some(UiAction::CycleIdleBloomDelay),
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Sembunyikan Banner Notif Windows (ShowBanner=0 aman)",
        if state.settings.hide_windows_banners { "Tersembunyi" } else { "Normal" },
        state.settings.hide_windows_banners,
        UiAction::ToggleHideWindowsBanners,
        None,
        p,
    );
    y += 34.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 28.0),
        "Mulai Otomatis Bersama Windows (HKCU Run)",
        if state.settings.start_with_windows { "Aktif" } else { "Manual" },
        state.settings.start_with_windows,
        UiAction::ToggleStartWithWindows,
        None,
        p,
    );
}

fn render_notif_style_settings(
    c: &Canvas<'_>,
    area: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let mut y = area.y;
    let gap = 6.0;

    // 1. Pilih 1 dari 5 gaya UI notif minimalis
    c.draw_text_top(
        "5 Gaya UI Notif Minimalis (melebar adaptif untuk pesan panjang)",
        RectF::new(area.x, y, area.w, 15.0),
        11.2,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    y += 18.0;
    let bw5 = ((area.w - gap * 4.0) / 5.0).max(52.0);
    for (i, &style) in NotifUiStyle::ALL.iter().enumerate() {
        let r = RectF::new(area.x + (i as f32) * (bw5 + gap), y, bw5, 24.0);
        let act = UiAction::SetNotifUiStyle(style);
        draw_option_pill(
            c,
            hits,
            r,
            style.label_id(),
            state.settings.notif_ui_style == style,
            state.hovered_action == Some(act),
            act,
            p,
        );
    }
    y += 29.0;

    // 1b. Kontrol Bloom Cahaya Tepi Notif (ON/OFF + Mode Warna Otomatis App / Warna Tetap + Intensitas)
    {
        let row = RectF::new(area.x, y, area.w, 24.0);
        let toggle_w = 38.0;
        let toggle_h = 20.0;
        let toggle_r = RectF::new(
            row.right() - toggle_w,
            row.center_y() - toggle_h * 0.5,
            toggle_w,
            toggle_h,
        );
        let int_w = 48.0;
        let int_r = RectF::new(toggle_r.x - 6.0 - int_w, row.center_y() - 11.0, int_w, 22.0);
        let mode_w = 104.0;
        let mode_r = RectF::new(int_r.x - 6.0 - mode_w, row.center_y() - 11.0, mode_w, 22.0);
        let swatch_col = state
            .settings
            .notif_edge_bloom_mode
            .fixed_hex()
            .map(|h| Rgba::from_hex(h, 1.0))
            .unwrap_or(p.accent_green);
        let text_w = (mode_r.x - row.x - 8.0).max(80.0);
        c.draw_text(
            "Bloom Tepi Notif (warna sesuai aplikasi + intensitas)",
            RectF::new(row.x, row.y, text_w, row.h),
            11.0,
            TextWeight::SemiBold,
            TextAlign::Left,
            p.text_primary,
        );
        draw_colored_pill(
            c,
            hits,
            mode_r,
            state.settings.notif_edge_bloom_mode.label_id(),
            None,
            if state.settings.notif_edge_bloom_enabled {
                swatch_col.with_alpha(0.22)
            } else {
                p.card_hover_bg.with_alpha(0.5)
            },
            if state.settings.notif_edge_bloom_enabled {
                swatch_col
            } else {
                p.text_muted
            },
            UiAction::CycleNotifEdgeBloomMode,
        );
        let int_label = format!("{}%", state.settings.notif_edge_bloom_intensity);
        draw_colored_pill(
            c,
            hits,
            int_r,
            &int_label,
            None,
            p.card_hover_bg,
            if state.settings.notif_edge_bloom_enabled {
                p.accent_blue
            } else {
                p.text_muted
            },
            UiAction::CycleNotifEdgeBloomIntensity,
        );
        draw_ios_toggle(
            c,
            hits,
            toggle_r,
            state.settings.notif_edge_bloom_enabled,
            UiAction::ToggleNotifEdgeBloom,
            p,
        );
    }
    y += 29.0;

    // 2. Filter granular: atur notif apa saja yang boleh muncul
    c.draw_text_top(
        "Pilih Notif yang Muncul (otomatis sopan saat rapat / mic aktif)",
        RectF::new(area.x, y, area.w, 15.0),
        11.2,
        TextWeight::SemiBold,
        TextAlign::Left,
        p.text_secondary,
    );
    y += 18.0;

    draw_toggle_row(
        c,
        hits,
        RectF::new(area.x, y, area.w, 22.0),
        "Notifikasi Windows (muncul di Notch meski Banner Win disembunyikan)",
        if state.settings.notif_windows_enabled { "Aktif" } else { "Mati" },
        state.settings.notif_windows_enabled,
        UiAction::ToggleNotifWindows,
        None,
        p,
    );
    y += 24.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(area.x, y, area.w, 22.0),
        "Waktu Salat (10m sebelum & tepat masuk waktu)",
        if state.settings.prayer_reminder_enabled { "Aktif" } else { "Mati" },
        state.settings.prayer_reminder_enabled,
        UiAction::TogglePrayerReminder,
        None,
        p,
    );
    y += 24.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(area.x, y, area.w, 22.0),
        "Sapaan Idle & 'Hi!' (saat laptop diam tidak dipakai)",
        if state.settings.notif_greeting_enabled { "Aktif" } else { "Mati" },
        state.settings.notif_greeting_enabled,
        UiAction::ToggleNotifGreeting,
        None,
        p,
    );
    y += 24.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(area.x, y, area.w, 22.0),
        "Fokus Mengetik, Istirahat Mata 20-20-20 & Pomodoro",
        if state.settings.notif_typing_care_enabled { "Aktif" } else { "Mati" },
        state.settings.notif_typing_care_enabled,
        UiAction::ToggleNotifTypingCare,
        None,
        p,
    );
    y += 24.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(area.x, y, area.w, 22.0),
        "Musik (bisikan judul ringkas & lirik live saat ganti lagu)",
        if state.settings.notif_music_enabled { "Aktif" } else { "Mati" },
        state.settings.notif_music_enabled,
        UiAction::ToggleNotifMusic,
        None,
        p,
    );
    y += 24.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(area.x, y, area.w, 22.0),
        "Minum Air per Jam & Peringatan Baterai Lemah",
        if state.settings.notif_wellness_battery_enabled { "Aktif" } else { "Mati" },
        state.settings.notif_wellness_battery_enabled,
        UiAction::ToggleNotifWellnessBattery,
        None,
        p,
    );
    y += 26.0;

    // 3. Baris 6 tombol uji cepat kondisi lapangan + Notifikasi Windows langsung di kapsul atas
    c.draw_text_top(
        "Uji langsung di notch atas:",
        RectF::new(area.x, y, area.w, 14.0),
        10.5,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_muted,
    );
    y += 16.0;
    let bw6 = (area.w - gap * 5.0) / 6.0;
    let tests: [(&str, UiAction); 6] = [
        ("Notif Win", UiAction::CompanionTestWindowsNotif),
        ("Salat", UiAction::CompanionTestPrayerReminder),
        ("Idle Hi!", UiAction::CompanionTestGreeting),
        ("Ketik", UiAction::CompanionTestTypingCare),
        ("Musik", UiAction::CompanionTestMusic),
        ("Air", UiAction::CompanionTestWater),
    ];
    for (i, (lbl, act)) in tests.into_iter().enumerate() {
        let r = RectF::new(area.x + (i as f32) * (bw6 + gap), y, bw6, 23.0);
        let hov = state.hovered_action == Some(act);
        draw_colored_pill(
            c,
            hits,
            r,
            lbl,
            None,
            if hov {
                p.accent_blue
            } else {
                p.accent_blue.with_alpha(0.18)
            },
            if hov {
                Rgba::from_hex(0xFFFFFF, 1.0)
            } else {
                p.accent_blue
            },
            act,
        );
    }
}

fn render_nook_nav_settings(
    c: &Canvas<'_>,
    inner: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let mut y = inner.y;
    c.draw_text_top(
        "Beranda Nook, Suara Fokus & 7 Nada Prosedural",
        RectF::new(inner.x, y, inner.w, 20.0),
        13.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    y += 30.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "Mode Nook Lebar 5-Slot (OFF = Pulau Kompak ala Aya)",
        if state.settings.nook_wide { "Lebar" } else { "Kompak" },
        state.settings.nook_wide,
        UiAction::ToggleNookWide,
        None,
        p,
    );
    y += 38.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "Bar Navigasi Ikon ala Aya (OFF = Titik Minimal)",
        match state.settings.nav_style {
            NavBarStyle::Icons => "Ikon",
            NavBarStyle::Dots => "Titik",
        },
        state.settings.nav_style == NavBarStyle::Icons,
        UiAction::ToggleNavStyle,
        None,
        p,
    );
    y += 38.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "Suara Latar Fokus Offline (Hujan / Brown / Pink / Ombak)",
        state.settings.ambient_sound.label_id(),
        state.settings.ambient_sound != lumen_core::settings::AmbientSoundKind::Off,
        UiAction::CycleAmbientSound,
        Some(UiAction::CycleAmbientSound),
        p,
    );
    y += 38.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "7 Nada Notifikasi & Pengingat Prosedural (Klik badge untuk uji)",
        state.settings.tone_preset.label_id(),
        true,
        UiAction::CycleTonePreset,
        Some(UiAction::PlayTestTone),
        p,
    );
    y += 38.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "Floating Lyrics Window (Lirik LRCLIB melayang)",
        if state.floating_lyrics_open { "Terbuka" } else { "Tutup" },
        state.floating_lyrics_open,
        UiAction::ToggleFloatingLyrics,
        None,
        p,
    );
}

fn render_guard_settings(
    c: &Canvas<'_>,
    inner: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let mut y = inner.y;
    let anti_porn_count = default_domains().len();
    let anti_porn_kw_count = default_keywords().len();
    let custom_count = state.guard.blocker.domains.len();
    let custom_kw_count = state.guard.blocker.keywords.len();
    let total_active_dom = state.guard.effective_domains().len();
    let total_active_kw = state.guard.effective_keywords().len();

    c.draw_text_top(
        &format!(
            "Focus Guard · {total_active_dom} domain · {total_active_kw} kata kunci aktif"
        ),
        RectF::new(inner.x, y, inner.w, 18.0),
        12.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    y += 22.0;

    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 24.0),
        "Aktifkan Pemblokir Website (mematikan butuh cooldown 10 menit)",
        if state.guard.blocker.enabled { "Aktif" } else { "Mati" },
        state.guard.blocker.enabled,
        UiAction::GuardToggleEnabled,
        None,
        p,
    );
    y += 28.0;

    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 24.0),
        &format!("Anti-Porn 18+ (Global & Indonesia · {anti_porn_count} situs dewasa)"),
        if state.guard.blocker.default_list { "Aktif" } else { "Mati" },
        state.guard.blocker.default_list,
        UiAction::GuardToggleAntiPorn,
        None,
        p,
    );
    y += 29.0;

    // Baris tingkat ketat (3 mode) + Pasang/Sinkron Hosts + Pending
    let gap = 5.0;
    let mode_w = 78.0;
    for (i, mode) in [StrictMode::Warn, StrictMode::ForceClose, StrictMode::Lock]
        .into_iter()
        .enumerate()
    {
        let r = RectF::new(inner.x + (i as f32) * (mode_w + gap), y, mode_w, 23.0);
        let active = state.guard.blocker.strict_mode == mode;
        draw_colored_pill(
            c,
            hits,
            r,
            mode.label_id(),
            None,
            if active { p.accent_amber } else { p.shell_bg.with_alpha(0.65) },
            if active { Rgba::from_hex(0x000000, 1.0) } else { p.text_primary },
            UiAction::GuardSetStrictMode(mode),
        );
    }
    let hosts_x = inner.x + 3.0 * (mode_w + gap) + 4.0;
    let rem_w = (inner.right() - hosts_x).max(120.0);
    let pend_w = 88.0;
    let hosts_w = (rem_w - pend_w - gap).max(76.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(hosts_x, y, hosts_w, 23.0),
        if state.guard.blocker.hosts_applied {
            "Hosts Aktif · Sinkron"
        } else {
            "Pasang Hosts UAC"
        },
        None,
        if state.guard.blocker.hosts_applied {
            p.accent_green.with_alpha(0.22)
        } else {
            p.card_hover_bg
        },
        if state.guard.blocker.hosts_applied {
            p.accent_green
        } else {
            p.text_primary
        },
        UiAction::GuardInstallHostsHelper,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(hosts_x + hosts_w + gap, y, pend_w, 23.0),
        &format!("Pending ({})", state.guard.blocker.pending.len()),
        None,
        if state.guard.blocker.pending.is_empty() {
            p.shell_bg.with_alpha(0.55)
        } else {
            p.accent_red.with_alpha(0.28)
        },
        if state.guard.blocker.pending.is_empty() {
            p.text_muted
        } else {
            p.accent_red
        },
        UiAction::GuardCancelPending,
    );
    y += 29.0;

    // Baris input inline langsung di Settings: [Ketik domain baru...] [+ Blokir] [Cari situs terblokir...]
    let add_box_w = (inner.w * 0.45).max(160.0);
    let add_btn_w = 68.0;
    let search_x = inner.x + add_box_w + add_btn_w + gap * 2.0;
    let search_w = (inner.right() - search_x).max(100.0);

    let add_box = RectF::new(inner.x, y, add_box_w, 25.0);
    let add_focused = state.settings_input_focus == Some(SettingsInlineFocus::GuardAddDomain);
    c.fill_rounded_rect(add_box, 8.0, p.shell_bg.with_alpha(0.82));
    c.stroke_rounded_rect(
        add_box,
        8.0,
        if add_focused { 1.3 } else { 0.8 },
        if add_focused { p.accent_blue } else { Rgba::from_hex(0xFFFFFF, 0.14) },
    );
    let is_kw_tab = state.guard_list_filter == 1;
    let add_lbl = if state.settings_guard_input.is_empty() {
        if add_focused {
            if is_kw_tab {
                "Ketik kata kunci (mis. judol, slot gacor)|".to_string()
            } else {
                "Domain (reddit.com) / kata kunci (judol)|".to_string()
            }
        } else if is_kw_tab {
            "Klik untuk tambah kata kunci blokir...".to_string()
        } else {
            "Tambah domain atau kata kunci blokir...".to_string()
        }
    } else if add_focused {
        format!("{}|", state.settings_guard_input)
    } else {
        state.settings_guard_input.clone()
    };
    c.draw_text(
        &add_lbl,
        RectF::new(add_box.x + 8.0, add_box.y, add_box.w - 16.0, add_box.h),
        10.0,
        TextWeight::Medium,
        TextAlign::Left,
        if state.settings_guard_input.is_empty() { p.text_muted } else { p.text_primary },
    );
    hits.push(add_box, UiAction::SettingsFocusGuardAdd);

    draw_colored_pill(
        c,
        hits,
        RectF::new(add_box.right() + gap, y, add_btn_w, 25.0),
        if is_kw_tab { "+ Kata" } else { "+ Blokir" },
        None,
        if is_kw_tab {
            Rgba::from_hex(0xA78BFA, 1.0)
        } else {
            p.accent_blue
        },
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::SettingsSubmitGuardAdd,
    );

    let search_box = RectF::new(search_x, y, search_w, 25.0);
    let search_focused = state.settings_input_focus == Some(SettingsInlineFocus::GuardSearch);
    c.fill_rounded_rect(search_box, 8.0, p.shell_bg.with_alpha(0.82));
    c.stroke_rounded_rect(
        search_box,
        8.0,
        if search_focused { 1.3 } else { 0.8 },
        if search_focused { p.accent_blue } else { Rgba::from_hex(0xFFFFFF, 0.14) },
    );
    let search_lbl = if state.guard_search_query.is_empty() {
        if search_focused {
            "Cari domain / kata...|".to_string()
        } else {
            "Cari situs / kata kunci...".to_string()
        }
    } else if search_focused {
        format!("{}|", state.guard_search_query)
    } else {
        state.guard_search_query.clone()
    };
    c.draw_text(
        &search_lbl,
        RectF::new(search_box.x + 8.0, search_box.y, search_box.w - 16.0, search_box.h),
        10.0,
        TextWeight::Medium,
        TextAlign::Left,
        if state.guard_search_query.is_empty() { p.text_muted } else { p.text_primary },
    );
    hits.push(search_box, UiAction::SettingsFocusGuardSearch);
    y += 30.0;

    // 4 Tab filter daftar blokir: Domain | Kata Kunci | Anti-Porn 18+ | Semua
    let f_tabs = [
        (format!("Domain ({custom_count})"), 0usize),
        (
            format!("Kata Kunci ({})", custom_kw_count + anti_porn_kw_count),
            1usize,
        ),
        (format!("Anti-Porn ({anti_porn_count})"), 2usize),
        (
            format!(
                "Semua ({})",
                custom_count + custom_kw_count + anti_porn_count + anti_porn_kw_count
            ),
            3usize,
        ),
    ];
    let fw = ((inner.w - gap * 3.0) / 4.0).max(80.0);
    for (lbl, idx) in f_tabs {
        let r = RectF::new(inner.x + (idx as f32) * (fw + gap), y, fw, 21.0);
        let active = state.guard_list_filter == idx;
        draw_colored_pill(
            c,
            hits,
            r,
            &lbl,
            None,
            if active {
                if idx == 1 {
                    Rgba::from_hex(0xA78BFA, 1.0)
                } else {
                    p.accent_blue
                }
            } else {
                p.shell_bg.with_alpha(0.60)
            },
            if active { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
            UiAction::GuardListFilter(idx),
        );
    }
    y += 25.0;

    // Tabel 6 baris daftar domain & kata kunci terblokir (terlihat jelas + badge sumber + hapus kustom)
    let all_rows = state
        .guard
        .list_blocked_domains(state.guard_list_filter, &state.guard_search_query);
    let total_rows = all_rows.len();
    let per_page = 6usize;
    let total_pages = total_rows.div_ceil(per_page).max(1);
    let cur_page = state.guard_list_page.min(total_pages - 1);
    let start = cur_page * per_page;

    let row_h = 25.0;
    let row_gap = 3.0;
    if total_rows == 0 {
        let empty_r = RectF::new(inner.x, y, inner.w, 60.0);
        c.fill_rounded_rect(empty_r, 10.0, p.shell_bg.with_alpha(0.45));
        c.draw_text(
            if state.guard_list_filter == 0 && state.guard_search_query.is_empty() {
                "Belum ada domain kustom — ketik domain di atas lalu klik + Blokir"
            } else if state.guard_list_filter == 1 && state.guard_search_query.is_empty() {
                "Belum ada kata kunci — ketik kata/frasa di atas lalu klik + Kata"
            } else {
                "Tidak ada domain atau kata kunci yang cocok dengan pencarian"
            },
            empty_r,
            10.5,
            TextWeight::Medium,
            TextAlign::Center,
            p.text_muted,
        );
    } else {
        for (vis_idx, row) in all_rows.iter().skip(start).take(per_page).enumerate() {
            let ry = y + (vis_idx as f32) * (row_h + row_gap);
            let rr = RectF::new(inner.x, ry, inner.w, row_h);
            c.fill_rounded_rect(rr, 7.0, p.shell_bg.with_alpha(0.55));

            let badge_w = 96.0;
            let del_w = if row.is_custom { 56.0 } else { 0.0 };
            let name_w = (rr.w - badge_w - del_w - 22.0).max(100.0);
            let display_label = match row.kind {
                GuardEntryKind::Domain => row.domain.clone(),
                GuardEntryKind::Keyword => format!("\"{}\"", row.domain),
            };
            c.draw_text(
                &display_label,
                RectF::new(rr.x + 10.0, rr.y, name_w, rr.h),
                10.8,
                TextWeight::SemiBold,
                TextAlign::Left,
                p.text_primary,
            );

            let badge_r = RectF::new(rr.right() - badge_w - del_w - 8.0, rr.y + 3.0, badge_w, rr.h - 6.0);
            let kw_violet = Rgba::from_hex(0xA78BFA, 1.0);
            let (b_txt, b_bg, b_fg) = if row.pending_remove {
                ("Pending 10m", p.accent_amber.with_alpha(0.22), p.accent_amber)
            } else if row.is_custom && row.kind == GuardEntryKind::Keyword {
                ("Kata Kunci", kw_violet.with_alpha(0.22), kw_violet)
            } else if row.is_custom {
                ("Domain Kustom", p.accent_blue.with_alpha(0.22), p.accent_blue)
            } else if row.kind == GuardEntryKind::Keyword {
                ("Kata 18+", p.accent_green.with_alpha(0.20), p.accent_green)
            } else {
                ("Anti-Porn 18+", p.accent_green.with_alpha(0.20), p.accent_green)
            };
            c.fill_rounded_rect(badge_r, 6.0, b_bg);
            c.draw_text(b_txt, badge_r, 9.2, TextWeight::SemiBold, TextAlign::Center, b_fg);

            if row.is_custom {
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(rr.right() - del_w - 4.0, rr.y + 3.0, del_w, rr.h - 6.0),
                    "× Hapus",
                    None,
                    p.accent_red.with_alpha(0.22),
                    p.accent_red,
                    UiAction::GuardRemoveVisibleRow(vis_idx),
                );
            }
        }
    }

    // Bar paginasi bawah
    let foot_y = (inner.bottom() - 24.0).max(y + (per_page as f32) * (row_h + row_gap) + 2.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x, foot_y, 82.0, 23.0),
        "‹ Sebelum",
        None,
        p.card_hover_bg,
        if cur_page > 0 { p.text_primary } else { p.text_muted },
        UiAction::GuardListPageDelta(-1),
    );
    c.draw_text(
        &format!("Hal {} / {} · {} item (gulir roda mouse)", cur_page + 1, total_pages, total_rows),
        RectF::new(inner.x + 88.0, foot_y, (inner.w - 176.0).max(100.0), 23.0),
        10.0,
        TextWeight::Medium,
        TextAlign::Center,
        p.text_secondary,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.right() - 82.0, foot_y, 82.0, 23.0),
        "Berikut ›",
        None,
        p.card_hover_bg,
        if cur_page + 1 < total_pages { p.text_primary } else { p.text_muted },
        UiAction::GuardListPageDelta(1),
    );
}

fn render_utilities_ai_settings(
    c: &Canvas<'_>,
    inner: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let mut y = inner.y;
    let gap = 8.0;
    let sub_w = ((inner.w - gap) * 0.5).max(120.0);
    let pin_cnt = state.settings.launcher_pinned.len();
    for (lbl, idx) in [
        ("Utilitas, LAN & Asisten AI".to_string(), 0usize),
        (format!("Atur Aplikasi Launcher ({pin_cnt} pin)"), 1usize),
    ] {
        let r = RectF::new(inner.x + (idx as f32) * (sub_w + gap), y, sub_w, 25.0);
        let active = state.settings_utilities_subtab == idx;
        draw_colored_pill(
            c,
            hits,
            r,
            &lbl,
            None,
            if active { p.accent_blue } else { p.shell_bg.with_alpha(0.65) },
            if active { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
            UiAction::SettingsUtilitiesSubTab(idx),
        );
    }
    y += 32.0;

    if state.settings_utilities_subtab == 1 {
        c.draw_text_top(
            "Pilih aplikasi yang tampil di Notch Launcher (ikon asli Windows · klik Pin untuk atur):",
            RectF::new(inner.x, y, inner.w, 16.0),
            10.2,
            TextWeight::Medium,
            TextAlign::Left,
            p.text_secondary,
        );
        y += 20.0;

        let total = state.launcher_apps.len();
        let per_page = 7usize;
        let total_pages = total.div_ceil(per_page).max(1);
        let cur_page = state.settings_launcher_page.min(total_pages - 1);
        let start = cur_page * per_page;

        let row_h = 34.0;
        let row_gap = 4.0;
        const ACCENTS: [u32; 6] = [0x0A84FF, 0x30D158, 0xFF9F0A, 0xBF5AF2, 0x64D2FF, 0xFF453A];

        if total == 0 {
            c.draw_text(
                "Memindai aplikasi Start Menu & Desktop...",
                RectF::new(inner.x, y, inner.w, 80.0),
                11.0,
                TextWeight::Medium,
                TextAlign::Center,
                p.text_muted,
            );
        } else {
            for (vis, (abs_idx, app)) in state
                .launcher_apps
                .iter()
                .enumerate()
                .skip(start)
                .take(per_page)
                .enumerate()
            {
                let ry = y + (vis as f32) * (row_h + row_gap);
                let rr = RectF::new(inner.x, ry, inner.w, row_h);
                let pinned = state.is_launcher_app_pinned(abs_idx);
                c.fill_rounded_rect(
                    rr,
                    9.0,
                    if pinned { p.accent_blue.with_alpha(0.14) } else { p.shell_bg.with_alpha(0.55) },
                );

                // Ikon aplikasi Windows asli (24x24 DIP)
                let ic = RectF::new(rr.x + 8.0, rr.y + 5.0, 24.0, 24.0);
                if let Some(bmp) = &app.icon {
                    let _ = c.draw_bgra_bitmap(bmp, ic, 5.0);
                } else {
                    c.fill_rounded_rect(ic, 6.0, Rgba::from_hex(ACCENTS[abs_idx % ACCENTS.len()], 0.90));
                    let init: String = app
                        .name
                        .chars()
                        .filter(|ch| ch.is_alphanumeric())
                        .take(2)
                        .collect::<String>()
                        .to_uppercase();
                    c.draw_text(&init, ic, 9.5, TextWeight::Bold, TextAlign::Center, Rgba::from_hex(0xFFFFFF, 1.0));
                }

                c.draw_text(
                    &app.name,
                    RectF::new(ic.right() + 10.0, rr.y, (rr.w - 134.0).max(90.0), rr.h),
                    11.0,
                    TextWeight::SemiBold,
                    TextAlign::Left,
                    p.text_primary,
                );

                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(rr.right() - 88.0, rr.y + 5.0, 80.0, 24.0),
                    if pinned { "★ Tersemat" } else { "+ Pin" },
                    None,
                    if pinned { p.accent_blue } else { p.card_hover_bg },
                    if pinned { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_primary },
                    UiAction::LauncherTogglePin(abs_idx),
                );
            }
        }

        let foot_y = inner.bottom() - 24.0;
        draw_colored_pill(
            c,
            hits,
            RectF::new(inner.x, foot_y, 76.0, 23.0),
            "‹ Prev",
            None,
            p.card_hover_bg,
            if cur_page > 0 { p.text_primary } else { p.text_muted },
            UiAction::SettingsLauncherPageDelta(-1),
        );
        c.draw_text(
            &format!("Hal {} / {} · {} aplikasi", cur_page + 1, total_pages, total),
            RectF::new(inner.x + 82.0, foot_y, (inner.w - 252.0).max(90.0), 23.0),
            10.0,
            TextWeight::Medium,
            TextAlign::Center,
            p.text_secondary,
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(inner.right() - 166.0, foot_y, 76.0, 23.0),
            "Next ›",
            None,
            p.card_hover_bg,
            if cur_page + 1 < total_pages { p.text_primary } else { p.text_muted },
            UiAction::SettingsLauncherPageDelta(1),
        );
        draw_colored_pill(
            c,
            hits,
            RectF::new(inner.right() - 84.0, foot_y, 84.0, 23.0),
            "Launchpad",
            None,
            p.accent_blue,
            Rgba::from_hex(0xFFFFFF, 1.0),
            UiAction::ToggleLaunchpad,
        );
        return;
    }

    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "Server LAN Transfer File HP <-> PC (QR Code port 8731)",
        if state.lan_transfer_active { "Aktif" } else { "Mati" },
        state.lan_transfer_active,
        UiAction::ToolToggleLanTransfer,
        None,
        p,
    );
    y += 36.0;
    draw_toggle_row(
        c,
        hits,
        RectF::new(inner.x, y, inner.w, 30.0),
        "Teleprompter Kamera Melayang (hingga 200k karakter)",
        if state.prompter.open { "Terbuka" } else { "Tutup" },
        state.prompter.open,
        UiAction::ToolTogglePrompter,
        None,
        p,
    );
    y += 38.0;
    let bw = ((inner.w - gap * 2.0) / 3.0).max(90.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x, y, bw, 28.0),
        "Snip + WinRT OCR",
        None,
        p.accent_blue,
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::ToolScreenSnipOcr,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x + bw + gap, y, bw, 28.0),
        &format!("Color {}", state.last_picked_color_hex),
        None,
        p.card_hover_bg,
        p.text_primary,
        UiAction::ToolColorPicker,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x + (bw + gap) * 2.0, y, bw, 28.0),
        "Refresh Kurs Live",
        None,
        p.card_hover_bg,
        p.accent_green,
        UiAction::FinanceRefreshRates,
    );
    y += 38.0;
    let ai_status = if state.ai_key_configured {
        "Asisten AI Gemini BYOK: Kunci terenkripsi DPAPI siap dipakai."
    } else {
        "Asisten AI Gemini BYOK: Salin API Key Gemini ke clipboard lalu klik Simpan Key."
    };
    c.draw_text_top(
        ai_status,
        RectF::new(inner.x, y, inner.w, 18.0),
        10.5,
        TextWeight::Medium,
        TextAlign::Left,
        if state.ai_key_configured { p.accent_green } else { p.text_secondary },
    );
    y += 24.0;
    let bw2 = ((inner.w - gap) * 0.5).max(100.0);
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x, y, bw2, 28.0),
        "Simpan Gemini Key (Clipboard)",
        None,
        p.card_hover_bg,
        p.accent_blue,
        UiAction::ToolAiSaveKeyFromClipboard,
    );
    draw_colored_pill(
        c,
        hits,
        RectF::new(inner.x + bw2 + gap, y, bw2, 28.0),
        "Tanya / Ringkas Clipboard",
        None,
        p.accent_blue,
        Rgba::from_hex(0xFFFFFF, 1.0),
        UiAction::ToolAiAskClipboard,
    );
}

fn render_dock_pro_settings(
    c: &Canvas<'_>,
    inner: RectF,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    let mut y = inner.y;
    let gap = 6.0;
    let sub_w = ((inner.w - gap * 2.0) / 3.0).max(96.0);
    let w_cnt = state.settings.desktop_widgets.len();
    for (lbl, idx) in [
        ("Dock & Top Bar".to_string(), 0usize),
        (format!("Multi-Widget ({w_cnt}/6)"), 1usize),
        ("Wallpaper & Layar".to_string(), 2usize),
    ] {
        let r = RectF::new(inner.x + (idx as f32) * (sub_w + gap), y, sub_w, 25.0);
        let active = state.settings_pro_subtab == idx;
        draw_colored_pill(
            c,
            hits,
            r,
            &lbl,
            None,
            if active { p.accent_blue } else { p.shell_bg.with_alpha(0.65) },
            if active { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_secondary },
            UiAction::SettingsProSubTab(idx),
        );
    }
    y += 32.0;

    match state.settings_pro_subtab {
        1 => {
            c.draw_text_top(
                "Tampilkan hingga 6 Desktop Widget sekaligus (tarik bebas, snap 16 DIP, & ubah ukuran S/M/L):",
                RectF::new(inner.x, y, inner.w, 16.0),
                10.2,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_secondary,
            );
            y += 22.0;

            let cols = 2usize;
            let cw = (inner.w - gap) * 0.5;
            let ch = 40.0;
            for (i, kind) in DesktopWidgetKind::ALL.into_iter().enumerate() {
                let col = (i % cols) as f32;
                let row = (i / cols) as f32;
                let r = RectF::new(inner.x + col * (cw + gap), y + row * (ch + 6.0), cw, ch);
                let active = state.settings.desktop_widgets.iter().any(|w| w.kind == kind);
                c.fill_rounded_rect(
                    r,
                    10.0,
                    if active { p.accent_blue.with_alpha(0.18) } else { p.shell_bg.with_alpha(0.55) },
                );
                c.stroke_rounded_rect(
                    r,
                    10.0,
                    0.9,
                    if active { p.accent_blue.with_alpha(0.55) } else { Rgba::from_hex(0xFFFFFF, 0.08) },
                );
                let ic = match kind {
                    DesktopWidgetKind::Clock => IconKind::Timer,
                    DesktopWidgetKind::Prayer => IconKind::Crescent,
                    DesktopWidgetKind::Music => IconKind::Music,
                    DesktopWidgetKind::Water => IconKind::Droplet,
                    DesktopWidgetKind::Tasks => IconKind::Sliders,
                    DesktopWidgetKind::StreakGuard => IconKind::Shield,
                    DesktopWidgetKind::System => IconKind::Cpu,
                    DesktopWidgetKind::Calendar => IconKind::Calendar,
                    DesktopWidgetKind::Notes => IconKind::Bell,
                    DesktopWidgetKind::PhotoGallery => IconKind::Spark,
                };
                draw_icon(
                    c,
                    ic,
                    RectF::new(r.x + 10.0, r.center_y() - 7.0, 14.0, 14.0),
                    if active { p.accent_blue } else { p.text_secondary },
                );
                c.draw_text(
                    kind.label_id(),
                    RectF::new(r.x + 30.0, r.y, (r.w - 94.0).max(70.0), r.h),
                    11.0,
                    TextWeight::SemiBold,
                    TextAlign::Left,
                    p.text_primary,
                );
                let badge_r = RectF::new(r.right() - 60.0, r.center_y() - 10.0, 52.0, 20.0);
                c.fill_rounded_rect(
                    badge_r,
                    7.0,
                    if active { p.accent_green.with_alpha(0.24) } else { p.card_bg },
                );
                c.draw_text(
                    if active { "Aktif" } else { "+ Pilih" },
                    badge_r,
                    9.5,
                    TextWeight::Bold,
                    TextAlign::Center,
                    if active { p.accent_green } else { p.text_muted },
                );
                hits.push(r, UiAction::WidgetToggleKind(kind));
            }

            let foot_y = inner.bottom() - 28.0;
            let bw3 = ((inner.w - gap * 2.0) / 3.0).max(90.0);
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x, foot_y, bw3, 26.0),
                "Tutup Semua Widget",
                None,
                p.accent_red.with_alpha(0.22),
                p.accent_red,
                UiAction::WidgetClearAll,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + bw3 + gap, foot_y, bw3, 26.0),
                "Ekspor Tata Letak",
                None,
                p.card_hover_bg,
                p.text_primary,
                UiAction::ExportLayoutJson,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + (bw3 + gap) * 2.0, foot_y, bw3, 26.0),
                "Impor Tata Letak",
                None,
                p.card_hover_bg,
                p.accent_blue,
                UiAction::ImportLayoutJson,
            );
        }
        2 => {
            c.draw_text_top(
                "Proyeksi Multi-Layar Windows (DisplaySwitch Resmi)",
                RectF::new(inner.x, y, inner.w, 16.0),
                11.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.text_primary,
            );
            y += 22.0;
            let pw = ((inner.w - gap * 3.0) / 4.0).max(76.0);
            for (i, mode) in DisplayProjectionMode::ALL.into_iter().enumerate() {
                let active = state.settings.display_projection == mode;
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(inner.x + (i as f32) * (pw + gap), y, pw, 28.0),
                    mode.label_id(),
                    None,
                    if active { p.accent_blue } else { p.shell_bg.with_alpha(0.65) },
                    if active { Rgba::from_hex(0xFFFFFF, 1.0) } else { p.text_primary },
                    UiAction::ControlCenterSetProjection(mode),
                );
            }
            y += 38.0;

            c.draw_text_top(
                "Studio Wallpaper Prosedural (1920×1080 · 100% Offline)",
                RectF::new(inner.x, y, inner.w, 16.0),
                11.0,
                TextWeight::Bold,
                TextAlign::Left,
                p.text_primary,
            );
            y += 22.0;
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 28.0),
                "Preset Wallpaper Prosedural (klik badge untuk ganti gaya)",
                state.settings.wallpaper_kind.label_id(),
                true,
                UiAction::CycleWallpaperKind,
                Some(UiAction::CycleWallpaperKind),
                p,
            );
            y += 33.0;
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 28.0),
                "Tekstur Film Grain Halus pada Wallpaper",
                if state.settings.wallpaper_grain { "Aktif" } else { "Mulus" },
                state.settings.wallpaper_grain,
                UiAction::ToggleWallpaperGrain,
                None,
                p,
            );
            y += 33.0;
            let rot_lbl = if state.settings.wallpaper_auto_rotate_mins == 0 {
                "Manual".to_string()
            } else {
                format!("Tiap {}m", state.settings.wallpaper_auto_rotate_mins)
            };
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 28.0),
                "Rotasi Otomatis Preset Wallpaper",
                &rot_lbl,
                state.settings.wallpaper_auto_rotate_mins > 0,
                UiAction::CycleWallpaperRotate,
                Some(UiAction::CycleWallpaperRotate),
                p,
            );
            y += 38.0;

            let bw3 = ((inner.w - gap * 2.0) / 3.0).max(96.0);
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x, y, bw3, 30.0),
                "Terapkan Wallpaper",
                None,
                p.accent_green.with_alpha(0.24),
                p.accent_green,
                UiAction::ApplyProceduralWallpaper,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + bw3 + gap, y, bw3, 30.0),
                "Control Center",
                None,
                p.accent_blue,
                Rgba::from_hex(0xFFFFFF, 1.0),
                UiAction::ToggleControlCenterFlyout,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + (bw3 + gap) * 2.0, y, bw3, 30.0),
                "Standby OLED",
                None,
                p.card_hover_bg,
                p.accent_amber,
                UiAction::ToggleStandby,
            );
            y += 38.0;

            let bw5 = ((inner.w - gap * 4.0) / 5.0).max(60.0);
            let quick = [
                ("Kunci PC", UiAction::ControlCenterLockPc),
                ("Tidur", UiAction::ControlCenterSleepPc),
                ("Wi-Fi", UiAction::ControlCenterOpenWifi),
                ("Bluetooth", UiAction::ControlCenterOpenBluetooth),
                ("Night Light", UiAction::ControlCenterNightLight),
            ];
            for (i, (lbl, act)) in quick.into_iter().enumerate() {
                draw_colored_pill(
                    c,
                    hits,
                    RectF::new(inner.x + (i as f32) * (bw5 + gap), y, bw5, 26.0),
                    lbl,
                    None,
                    p.shell_bg.with_alpha(0.70),
                    p.text_secondary,
                    act,
                );
            }
        }
        _ => {
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 26.0),
                "Bottom Dock macOS (Ikon Asli + DWM Preview + Menu Klik-Kanan)",
                if state.settings.dock_enabled { "Aktif" } else { "Mati" },
                state.settings.dock_enabled,
                UiAction::ToggleDock,
                None,
                p,
            );
            y += 30.0;
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 26.0),
                "Efek Pembesaran & Gaya Material Dock",
                state.settings.dock_material.label_id(),
                state.settings.dock_magnify,
                UiAction::ToggleDockMagnify,
                Some(UiAction::CycleDockMaterial),
                p,
            );
            y += 30.0;
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 26.0),
                "Desktop Top Menu Bar ala macOS (Menu Aplikasi + Control Center)",
                if state.settings.topbar_enabled { "Aktif" } else { "Mati" },
                state.settings.topbar_enabled,
                UiAction::ToggleTopBar,
                None,
                p,
            );
            y += 30.0;
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 26.0),
                "Sembunyikan Taskbar Windows Aman (pulih otomatis saat keluar)",
                if state.settings.dock_hide_taskbar { "Tersembunyi" } else { "Tampil" },
                state.settings.dock_hide_taskbar,
                UiAction::ToggleDockHideTaskbar,
                None,
                p,
            );
            y += 30.0;
            draw_toggle_row(
                c,
                hits,
                RectF::new(inner.x, y, inner.w, 26.0),
                "Caps Lock HUD Ringkas di Notch (deteksi status tombol)",
                if state.settings.caps_lock_hud_enabled { "Aktif" } else { "Mati" },
                state.settings.caps_lock_hud_enabled,
                UiAction::ToggleCapsLockHud,
                None,
                p,
            );
            y += 34.0;

            // Kartu info live Windows Pro (Profil Browser + Recycle Bin + Panduan Interaksi)
            let info_r = RectF::new(inner.x, y, inner.w, 60.0);
            c.fill_rounded_rect(info_r, 10.0, p.shell_bg.with_alpha(0.55));
            let prof_line = if state.browser_profiles.is_empty() {
                "Profil Browser: menunggu deteksi Chrome / Edge / Brave".to_string()
            } else {
                let list: Vec<String> = state
                    .browser_profiles
                    .iter()
                    .map(|b| format!("{}: {}", b.browser, b.profile_name))
                    .collect();
                format!("Profil Browser: {}", list.join("  ·  "))
            };
            c.draw_text_top(
                &prof_line,
                RectF::new(info_r.x + 10.0, info_r.y + 7.0, info_r.w - 20.0, 15.0),
                10.0,
                TextWeight::SemiBold,
                TextAlign::Left,
                p.accent_blue,
            );
            c.draw_text_top(
                &format!(
                    "Recycle Bin: {} item ({})  ·  Downloads Stack: {} berkas terbaru",
                    state.recycle_bin_stats.item_count,
                    format_bytes_short(state.recycle_bin_stats.total_bytes),
                    state.dock_downloads_entries.len()
                ),
                RectF::new(info_r.x + 10.0, info_r.y + 24.0, info_r.w - 20.0, 15.0),
                9.8,
                TextWeight::Medium,
                TextAlign::Left,
                p.text_primary,
            );
            c.draw_text_top(
                "Tip: Hover ikon Dock aktif untuk Live Preview · Klik-kanan untuk Pin/Tutup · Klik jam Top Bar untuk Control Center.",
                RectF::new(info_r.x + 10.0, info_r.y + 41.0, info_r.w - 20.0, 14.0),
                9.2,
                TextWeight::Regular,
                TextAlign::Left,
                p.text_muted,
            );
            y += 68.0;

            let bw4 = ((inner.w - gap * 3.0) / 4.0).max(74.0);
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x, y, bw4, 28.0),
                "Control Center",
                None,
                p.accent_blue,
                Rgba::from_hex(0xFFFFFF, 1.0),
                UiAction::ToggleControlCenterFlyout,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + bw4 + gap, y, bw4, 28.0),
                "Launchpad",
                None,
                p.card_hover_bg,
                p.text_primary,
                UiAction::ToggleLaunchpad,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + (bw4 + gap) * 2.0, y, bw4, 28.0),
                "Standby OLED",
                None,
                p.card_hover_bg,
                p.accent_amber,
                UiAction::ToggleStandby,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + (bw4 + gap) * 3.0, y, bw4, 28.0),
                "Atur Launcher",
                None,
                p.card_hover_bg,
                p.accent_green,
                UiAction::OpenLauncherSettings,
            );
            y += 34.0;

            let bw2 = ((inner.w - gap) * 0.5).max(110.0);
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x, y, bw2, 24.0),
                "Ekspor Tata Letak Pro (.json)",
                None,
                p.shell_bg.with_alpha(0.65),
                p.text_secondary,
                UiAction::ExportLayoutJson,
            );
            draw_colored_pill(
                c,
                hits,
                RectF::new(inner.x + bw2 + gap, y, bw2, 24.0),
                "Impor Tata Letak Pro (.json)",
                None,
                p.shell_bg.with_alpha(0.65),
                p.accent_blue,
                UiAction::ImportLayoutJson,
            );
        }
    }
}

fn render_about_settings(c: &Canvas<'_>, inner: RectF, p: &ThemePalette) {
    c.draw_text_top(
        "Lumen Notch v3 — Pure Native Rust",
        RectF::new(inner.x, inner.y, inner.w, 22.0),
        14.5,
        TextWeight::Bold,
        TextAlign::Left,
        p.text_primary,
    );
    c.draw_text_top(
        "Direct3D 11 · Direct2D 1 · DirectWrite · DirectComposition (0 WebView2, 0 Electron)",
        RectF::new(inner.x, inner.y + 30.0, inner.w, 18.0),
        11.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_secondary,
    );
    c.draw_text_top(
        "100% lokal & privat: 0 soket jaringan saat idle, RAM ~13 MB, CPU 0% saat diam.",
        RectF::new(inner.x, inner.y + 56.0, inner.w, 18.0),
        11.0,
        TextWeight::Regular,
        TextAlign::Left,
        p.accent_green,
    );
    c.draw_text_top(
        "Pintasan: Ctrl+K (Palette) · Ctrl+Shift+H (Mode Garis) · Ctrl+, (Pengaturan) · Scroll (Ganti Halaman)",
        RectF::new(inner.x, inner.y + 84.0, inner.w, 18.0),
        10.5,
        TextWeight::Regular,
        TextAlign::Left,
        p.text_muted,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_toggle_row(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    row: RectF,
    label: &str,
    badge: &str,
    on: bool,
    toggle_action: UiAction,
    badge_action: Option<UiAction>,
    p: &ThemePalette,
) {
    let toggle_w = 38.0;
    let toggle_h = 20.0;
    let toggle_r = RectF::new(
        row.right() - toggle_w,
        row.center_y() - toggle_h * 0.5,
        toggle_w,
        toggle_h,
    );
    let badge_w = 88.0;
    let badge_r = RectF::new(
        toggle_r.x - 8.0 - badge_w,
        row.center_y() - 11.0,
        badge_w,
        22.0,
    );
    let text_w = (badge_r.x - row.x - 8.0).max(80.0);
    c.draw_text(
        label,
        RectF::new(row.x, row.y, text_w, row.h),
        11.0,
        TextWeight::Medium,
        TextAlign::Left,
        p.text_primary,
    );
    if let Some(b_act) = badge_action {
        draw_colored_pill(
            c,
            hits,
            badge_r,
            badge,
            None,
            p.card_hover_bg,
            p.accent_blue,
            b_act,
        );
    } else {
        c.fill_rounded_rect(badge_r, 11.0, p.card_hover_bg.with_alpha(0.65));
        c.draw_text(
            badge,
            badge_r,
            10.0,
            TextWeight::Medium,
            TextAlign::Center,
            p.text_secondary,
        );
    }
    draw_ios_toggle(c, hits, toggle_r, on, toggle_action, p);
}
