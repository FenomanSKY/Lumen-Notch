// [Diubah oleh Gemini - 2026-12-13] Tambah skenario QA #61-#62 Halaman Berkas Pro (Rak Multi-File + Riwayat Copy Teks/File + Drop Tray Armed) = 62 skenario x 2 DPI (124 PNG)

pub mod nook_home;
pub mod notch_idle;
pub mod pages;
pub mod palette_ui;
pub mod pro_surfaces;
pub mod settings_ui;

use crate::canvas::Canvas;
use crate::device::GraphicsDevice;
use crate::scenes::notch_idle::{render_idle, IdleRenderBounds};
use crate::scenes::pages::{render_expanded, render_expanded_with_shell};
use crate::scenes::palette_ui::render_palette_window;
use crate::scenes::pro_surfaces::{
    render_cc_flyout_window, render_color_loupe_overlay, render_desktop_widget_window,
    render_dock_stack_window, render_dock_window, render_launchpad_window,
    render_multi_widget_window, render_snip_overlay, render_topbar_window,
};
use crate::scenes::settings_ui::render_settings_window;
use crate::snapshot::{save_bgra_png, PixelAudit};
use crate::surface::OffscreenSurface;
use crate::widgets::HitMap;
use notch_core::dock::{DesktopWidgetInstance, DesktopWidgetKind, DockStackKind, WidgetSize};
use notch_core::interaction::DragDodgePhase;
use notch_core::layout::{
    solve_bloom_base_rect, solve_expanded_geometry, solve_idle_geometry, RectF,
};
use notch_core::navigation::{InlineInputMode, InlineInputState, ShellState, UiAction};
use notch_core::settings::{
    NavBarStyle, NotchPage, NotchShape, NotifUiStyle, Settings, SurfaceMaterial, ThemeMode,
};
use notch_core::theme::{Rgba, ThemePalette};
use std::path::Path;
use windows::core::Result;

/// Batas aktif area interaktif notch (digunakan untuk `SetWindowRgn` & `WM_NCHITTEST` klik-tembus sempurna lintas proses).
#[derive(Debug, Clone)]
pub enum NotchHitArea {
    Idle(IdleRenderBounds),
    Expanded { shell: RectF, corner_radius: f32 },
}

impl NotchHitArea {
    /// Daftar persegi panjang + radius sudut (DIP lokal jendela) untuk membentuk `HRGN` Win32 presisi.
    pub fn region_shapes(&self) -> Vec<(RectF, f32)> {
        match self {
            NotchHitArea::Idle(b) => b.region_shapes(),
            NotchHitArea::Expanded {
                shell,
                corner_radius,
            } => {
                let mut out = vec![(*shell, *corner_radius)];
                if shell.y > 0.0 && shell.y <= 14.0 {
                    let inset = (*corner_radius * 0.5).min(shell.w * 0.2);
                    let bw = (shell.w - inset * 2.0).max(40.0);
                    out.push((RectF::new(shell.x + inset, 0.0, bw, shell.y + 4.0), 0.0));
                }
                out
            }
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        match self {
            NotchHitArea::Idle(b) => b.contains(x, y),
            NotchHitArea::Expanded { shell, .. } => {
                let top = if shell.y <= 14.0 { 0.0 } else { shell.y };
                x >= shell.x && x <= shell.right() && y >= top && y <= shell.bottom()
            }
        }
    }
}

/// Merender frame jendela notch utama (Idle, Expanded, atau GPU Dynamic Island Morph tengah transisi) ke Direct2D context yang aktif.
pub fn render_notch_frame(
    dev: &GraphicsDevice,
    canvas_w_dip: f32,
    state: &ShellState,
    hits: &mut HitMap,
) -> NotchHitArea {
    hits.clear();
    hits.set_hover_state(state.hovered_action, state.hover_anim_t);
    let palette = ThemePalette::resolve(
        state.settings.material,
        state.settings.theme,
        state.settings.surface_opacity,
    );
    let canvas = Canvas::new(dev, state.settings.language.is_rtl());
    canvas.clear_transparent();

    let t = state.expand_spring.value;
    let settled_idle = !state.expanded && t <= 0.008 && state.expand_spring.velocity.abs() < 0.025;
    let settled_expanded = state.expanded
        && (t - 1.0).abs() <= 0.008
        && state.expand_spring.velocity.abs() < 0.025;

    if settled_idle {
        let bounds = render_idle(&canvas, canvas_w_dip, state, &palette);
        return NotchHitArea::Idle(bounds);
    }
    if settled_expanded {
        let exp = render_expanded(&canvas, canvas_w_dip, state, &palette, hits);
        return NotchHitArea::Expanded {
            shell: exp.shell,
            corner_radius: exp.corner_radius,
        };
    }

    // --- Transisi GPU Dynamic Island Morph (Buka & Tutup 60-120Hz mulus, 0 snap, 0 SetWindowRgn thrash) ---
    let live_wings = state.music_playing || state.cam_active || state.mic_active;
    let shape = state.settings.effective_shape();
    let (idle_rect, idle_r) = if shape == NotchShape::Minimal || state.idle_bloom_active {
        let b = solve_bloom_base_rect(canvas_w_dip, &state.settings);
        (RectF::new(b.x, b.y, b.w, b.h.max(8.0)), 4.0)
    } else {
        let g = solve_idle_geometry(canvas_w_dip, &state.settings, live_wings, state.beat_level);
        (g.primary, g.corner_radius)
    };
    let exp_geo = solve_expanded_geometry(canvas_w_dip, &state.settings);

    let t_shell = t.clamp(0.0, 1.08);
    let t_clamped = t.clamp(0.0, 1.0);
    let cur_w = (idle_rect.w + (exp_geo.shell.w - idle_rect.w) * t_shell).max(24.0);
    let cur_h = (idle_rect.h + (exp_geo.shell.h - idle_rect.h) * t_shell).max(8.0);
    let cur_cx = idle_rect.center_x() + (exp_geo.shell.center_x() - idle_rect.center_x()) * t_clamped;
    let cur_y = (idle_rect.y + (exp_geo.shell.y - idle_rect.y) * t_clamped).max(0.0);
    let cur_shell = RectF::new(cur_cx - cur_w * 0.5, cur_y, cur_w, cur_h);
    let cur_r = (idle_r + (exp_geo.corner_radius - idle_r) * t_clamped).min(cur_h * 0.5);

    // 1. Satu cangkang pulau OLED yang memekar/menguncup organik + bayangan lembut
    canvas.fill_rounded_rect(
        RectF::new(
            cur_shell.x,
            cur_shell.y + 1.5,
            cur_shell.w,
            cur_shell.h + 0.8,
        ),
        cur_r,
        Rgba::from_hex(0x000000, 0.22 * (0.65 + 0.35 * t_clamped)),
    );
    canvas.fill_rounded_rect(cur_shell, cur_r, palette.shell_bg);

    // 2. Konten Idle memudar mulus di awal bukaan / masuk lembut di akhir penutupan (t: 0.0 -> 0.28)
    if t_clamped < 0.28 {
        let u = (1.0 - t_clamped / 0.28).clamp(0.0, 1.0);
        let idle_alpha = u * u * (3.0 - 2.0 * u);
        let idle_sx = (cur_w / idle_rect.w.max(24.0)).clamp(0.90, 1.12);
        let idle_sy = (cur_h / idle_rect.h.max(8.0)).clamp(0.90, 1.10);
        canvas.with_morph_layer(
            cur_shell,
            cur_r,
            idle_alpha,
            cur_shell.center_x(),
            cur_shell.y,
            idle_sx,
            idle_sy,
            || {
                let _ = render_idle(&canvas, canvas_w_dip, state, &palette);
            },
        );
    }

    // 3. Konten Menu Expanded muncul mulus & ikut memekar proporsional bersama cangkang (tanpa huruf terpotong di tepi!)
    if t_clamped > 0.20 {
        let raw_a = ((t_clamped - 0.20) / 0.54).clamp(0.0, 1.0);
        let content_alpha = raw_a * raw_a * (3.0 - 2.0 * raw_a);
        let ratio_x = (cur_w / exp_geo.shell.w.max(1.0)).clamp(0.45, 1.05);
        let ratio_y = (cur_h / exp_geo.shell.h.max(1.0)).clamp(0.32, 1.05);
        let fit_s = ratio_x.min(ratio_y * 1.18).clamp(0.48, 1.04);
        let sx = (ratio_x * 0.96 + 0.04 * t_shell).clamp(0.50, 1.04);
        let sy = (fit_s * 0.35 + ratio_y * 0.65).clamp(0.42, 1.04);
        canvas.with_morph_layer(
            cur_shell,
            cur_r,
            content_alpha,
            cur_shell.center_x(),
            cur_shell.y,
            sx,
            sy,
            || {
                let _ = render_expanded_with_shell(
                    &canvas,
                    canvas_w_dip,
                    state,
                    &palette,
                    hits,
                    false,
                );
            },
        );
    }

    // 4. Rim cangkang & kilau kaca halus selama morph berjalan
    if palette.shell_border.a > 0.01 {
        canvas.stroke_rounded_rect(cur_shell, cur_r, 0.9, palette.shell_border);
    }
    let morph_peak = (1.0 - (t_clamped - 0.5).abs() * 2.0).clamp(0.0, 1.0);
    if morph_peak > 0.05 {
        canvas.stroke_rounded_rect(
            cur_shell,
            cur_r,
            1.0,
            Rgba::from_hex(0xFFFFFF, 0.14 * morph_peak),
        );
    }

    // Kunci wilayah Win32 (`SetWindowRgn`) ke target final `exp_geo.shell` selama morph berjalan
    // sehingga 0 panggilan `SetWindowRgn` di tengah animasi (menghilangkan 100% stutter DWM di awal buka & saat tutup!).
    NotchHitArea::Expanded {
        shell: exp_geo.shell,
        corner_radius: exp_geo.corner_radius,
    }
}

/// Ringkasan satu skenario hasil render Headless WARP QA.
#[derive(Debug, Clone)]
pub struct SnapshotReport {
    pub name: String,
    pub dpi: f32,
    pub audit: PixelAudit,
    pub hit_overlap: bool,
}

/// Merender seluruh 18 skenario UI pada DPI 100% (96) dan 150% (144) ke folder `out_dir` memakai WARP.
pub fn render_all_qa_snapshots(out_dir: &Path) -> Result<Vec<SnapshotReport>> {
    let dev = GraphicsDevice::new_headless_warp()?;
    let mut reports = Vec::new();

    for &(dpi, suffix) in &[(96.0_f32, "100"), (144.0_f32, "150")] {
        let scale = dpi / 96.0;
        let notch_scenarios = build_notch_qa_scenarios();

        for (name, state, canvas_w_dip, canvas_h_dip) in notch_scenarios {
            let w_px = (canvas_w_dip * scale).round() as u32;
            let h_px = (canvas_h_dip * scale).round() as u32;
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let mut hits = HitMap::default();

            surface.begin_draw(&dev);
            let _ = render_notch_frame(&dev, canvas_w_dip, &state, &mut hits);
            surface.end_draw(&dev)?;

            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("{name}-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;

            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // Settings window (800x540 dip) — Umum (Interaksi + Notif 5 Gaya) + Tampilan + Guard (Domain & Kata Kunci) + Launcher + Pro 3 Sub-Tab
        let settings_variants: [(&str, usize, usize, usize, usize, usize); 8] = [
            ("13-settings-window", 1, 0, 0, 0, 0),
            ("31-settings-guard-antiporn", 3, 0, 0, 0, 0),
            ("32-settings-launcher-pins", 4, 0, 1, 0, 0),
            ("33-settings-pro-dock", 5, 0, 0, 0, 0),
            ("34-settings-pro-widgets", 5, 0, 0, 1, 0),
            ("35-settings-pro-wallpaper", 5, 0, 0, 2, 0),
            ("45-settings-notif-styles", 0, 1, 0, 0, 0),
            ("48-settings-guard-keywords", 3, 0, 0, 0, 1),
        ];
        for (sname, tab, gen_sub, util_sub, pro_sub, guard_tab) in settings_variants {
            let (cw, ch) = (800.0_f32, 540.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let mut state = ShellState::new(Settings::default());
            state.settings_tab = tab;
            state.settings_general_subtab = gen_sub;
            state.settings_utilities_subtab = util_sub;
            state.settings_pro_subtab = pro_sub;
            state.guard_list_filter = guard_tab;
            if guard_tab == 1 {
                let _ = state.guard.add_keyword("judol");
                let _ = state.guard.add_keyword("slot gacor");
                let _ = state.guard.add_keyword("shorts");
            }
            state.settings.toggle_desktop_widget_kind(DesktopWidgetKind::Clock);
            state.settings.toggle_desktop_widget_kind(DesktopWidgetKind::Music);
            state.settings.toggle_desktop_widget_kind(DesktopWidgetKind::Water);
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 100);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            render_settings_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("{sname}-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // Command Palette Ctrl+K (520x320 dip)
        {
            let (cw, ch) = (520.0_f32, 320.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let mut state = ShellState::new(Settings::default());
            state.palette_open = true;
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            render_palette_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("14-command-palette-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // Bottom Dock ala macOS (640x92 dip, dengan hover magnification)
        {
            let (cw, ch) = (640.0_f32, 92.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let mut state = ShellState::new(Settings::default());
            state.dock_hover_x = Some(320.0);
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            let _ = render_dock_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("24-dock-macos-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // Desktop Widget Melayang (260x132 dip)
        {
            let (cw, ch) = (260.0_f32, 132.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            let _ = render_desktop_widget_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("25-desktop-widget-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // 27: Desktop Top Menu Bar ala macOS (960x26 dip)
        {
            let (cw, ch) = (960.0_f32, 26.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            render_topbar_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("27-topbar-macos-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // 28: Fullscreen Launchpad (760x440 dip)
        {
            let (cw, ch) = (760.0_f32, 440.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let mut state = ShellState::new(Settings::default());
            state.launchpad_open = true;
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            render_launchpad_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("28-launchpad-fullscreen-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // 29 & 30: Screen Snip Region Overlay + Color Picker Loupe 9x9 (640x360 dip dengan kanvas sintetis)
        let (sw, sh) = (640u32, 360u32);
        let mut fake_screen = vec![0u8; (sw * sh * 4) as usize];
        for y in 0..sh {
            for x in 0..sw {
                let idx = ((y * sw + x) * 4) as usize;
                fake_screen[idx] = ((x * 255) / sw) as u8; // B
                fake_screen[idx + 1] = ((y * 255) / sh) as u8; // G
                fake_screen[idx + 2] = 48; // R
                fake_screen[idx + 3] = 255; // A
            }
        }
        {
            let (cw, ch) = (640.0_f32, 360.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            render_snip_overlay(
                &canvas,
                cw,
                ch,
                sw,
                sh,
                &fake_screen,
                Some(RectF::new(150.0, 96.0, 290.0, 148.0)),
                &p,
            );
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("29-snip-region-overlay-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: false,
            });
        }
        {
            let (cw, ch) = (640.0_f32, 360.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            let _ = render_color_loupe_overlay(&canvas, cw, ch, 1.0, sw, sh, &fake_screen, 260.0, 150.0, &p);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("30-color-loupe-overlay-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: false,
            });
        }

        // 37: macOS Control Center Flyout (316x342 dip)
        {
            let (cw, ch) = (316.0_f32, 342.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            let _ = render_cc_flyout_window(&canvas, cw, ch, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("37-cc-flyout-macos-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // 38: Dock Stack Popup Downloads (284x214 dip)
        {
            let (cw, ch) = (284.0_f32, 214.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            let _ = render_dock_stack_window(
                &canvas,
                cw,
                ch,
                DockStackKind::Downloads,
                &state,
                &p,
                &mut hits,
            );
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("38-dock-stack-downloads-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }

        // 39: Multi-Widget Music Player (260x138 dip)
        {
            let (cw, ch) = (260.0_f32, 138.0_f32);
            let (w_px, h_px) = ((cw * scale).round() as u32, (ch * scale).round() as u32);
            let surface = OffscreenSurface::new(&dev, w_px, h_px, dpi)?;
            let state = ShellState::new(Settings::default());
            let inst = DesktopWidgetInstance {
                id: 1,
                kind: DesktopWidgetKind::Music,
                x_dip: 0.0,
                y_dip: 0.0,
                size: WidgetSize::Medium,
                always_on_top: true,
            };
            let p = ThemePalette::resolve(state.settings.material, state.settings.theme, 98);
            let mut hits = HitMap::default();
            surface.begin_draw(&dev);
            let canvas = Canvas::new(&dev, false);
            let _ = render_multi_widget_window(&canvas, cw, ch, &inst, &state, &p, &mut hits);
            surface.end_draw(&dev)?;
            let bgra = surface.read_bgra(&dev)?;
            let audit = PixelAudit::analyze_bgra(w_px, h_px, &bgra);
            let file_name = format!("39-multi-widget-music-{suffix}.png");
            save_bgra_png(&out_dir.join(&file_name), w_px, h_px, &bgra)?;
            reports.push(SnapshotReport {
                name: file_name,
                dpi,
                audit,
                hit_overlap: hits.has_overlap(),
            });
        }
    }

    Ok(reports)
}

fn build_notch_qa_scenarios() -> Vec<(&'static str, ShellState, f32, f32)> {
    let mut out = Vec::new();

    // 01: Default Floating OLED Pill (Aya silhouette)
    let s1 = ShellState::new(Settings::default());
    out.push(("01-floating-idle", s1, 420.0, 80.0));

    // 02: Floating Drag-Aside Holding (2.1s countdown, menu NOT expanded)
    let mut s2 = ShellState::new(Settings::default());
    s2.drag.offset.snap(40.0, 24.0);
    s2.drag.phase = DragDodgePhase::Holding {
        remaining_ms: 2_100,
        total_ms: 3_000,
    };
    out.push(("02-floating-drag-hold", s2, 460.0, 110.0));

    // 03: Attached Apple MacBook Concave Notch + Live Wings
    let s3 = ShellState::new(Settings {
        shape: NotchShape::Attached,
        ..Settings::default()
    });
    out.push(("03-attached-idle", s3, 440.0, 76.0));

    // 04: Hide Overlay -> Mode Garis Bloom ala Glass Island (diam tenang 220x8 @ y=0)
    let mut s4 = ShellState::new(Settings {
        hidden_to_line: true,
        ..Settings::default()
    });
    s4.bloom_beat_level = 0.0;
    s4.bloom_beat_alpha = 0.0;
    out.push(("04-bloom-line-hidden", s4, 440.0, 48.0));

    // 05: Dual Notch
    let s5 = ShellState::new(Settings {
        shape: NotchShape::DualNotch,
        ..Settings::default()
    });
    out.push(("05-dual-idle", s5, 420.0, 76.0));

    // 06: Thin Notch
    let s6 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        ..Settings::default()
    });
    out.push(("06-thin-idle", s6, 380.0, 64.0));

    // 07: Expanded Compact Aya Home (Apple OLED Dark + Icon Nav Bar)
    let mut s7 = ShellState::new(Settings::default());
    s7.set_expanded(true);
    s7.expand_spring.snap(1.0);
    out.push(("07-nook-home-oled", s7, 540.0, 230.0));

    // 08: Expanded Wide Nook 5-Slot (Liquid Glass)
    let mut s8 = ShellState::new(Settings {
        material: SurfaceMaterial::LiquidGlass,
        nook_wide: true,
        ..Settings::default()
    });
    s8.set_expanded(true);
    s8.expand_spring.snap(1.0);
    out.push(("08-nook-home-glass", s8, 780.0, 260.0));

    // 09: Expanded Wide Nook 5-Slot (Light Theme)
    let mut s9 = ShellState::new(Settings {
        theme: ThemeMode::Light,
        nook_wide: true,
        ..Settings::default()
    });
    s9.set_expanded(true);
    s9.expand_spring.snap(1.0);
    out.push(("09-nook-home-light", s9, 780.0, 260.0));

    // 10: Music Page (Aya style with Dots pagination)
    let mut s10 = ShellState::new(Settings {
        nav_style: NavBarStyle::Dots,
        ..Settings::default()
    });
    s10.active_page = NotchPage::Music;
    s10.set_expanded(true);
    s10.expand_spring.snap(1.0);
    out.push(("10-page-music", s10, 540.0, 230.0));

    // 11: Focus / Pomodoro Tick Ruler Page (Aya style)
    let mut s11 = ShellState::new(Settings {
        nav_style: NavBarStyle::Dots,
        ..Settings::default()
    });
    s11.active_page = NotchPage::Focus;
    s11.set_expanded(true);
    s11.expand_spring.snap(1.0);
    out.push(("11-page-focus", s11, 540.0, 230.0));

    // 12: Drop Tray Files Page
    let mut s12 = ShellState::new(Settings::default());
    s12.active_page = NotchPage::Files;
    s12.set_expanded(true);
    s12.expand_spring.snap(1.0);
    out.push(("12-page-files", s12, 540.0, 230.0));

    // 15: Worship & Hydration Bottle Page (Aya style)
    let mut s15 = ShellState::new(Settings {
        nav_style: NavBarStyle::Dots,
        ..Settings::default()
    });
    s15.active_page = NotchPage::Worship;
    s15.set_expanded(true);
    s15.expand_spring.snap(1.0);
    out.push(("15-page-worship", s15, 540.0, 230.0));

    // 16: Live System & AI Tokens Page
    let mut s16 = ShellState::new(Settings::default());
    s16.active_page = NotchPage::System;
    s16.set_expanded(true);
    s16.expand_spring.snap(1.0);
    out.push(("16-page-system", s16, 540.0, 230.0));

    // 17: Tools & Notifications Page (Aya blue filter pills + iOS toggle + Icon Bar)
    let mut s17 = ShellState::new(Settings::default());
    s17.active_page = NotchPage::Tools;
    s17.set_expanded(true);
    s17.expand_spring.snap(1.0);
    out.push(("17-page-tools", s17, 540.0, 230.0));

    // 18: Agenda & Reminder Page (Aya style)
    let mut s18 = ShellState::new(Settings {
        nav_style: NavBarStyle::Dots,
        ..Settings::default()
    });
    s18.active_page = NotchPage::Agenda;
    s18.set_expanded(true);
    s18.expand_spring.snap(1.0);
    out.push(("18-page-agenda", s18, 540.0, 230.0));

    // 19: Focus Guard 3-Tingkat (Pemblokir Website unik MacBook Notch)
    let mut s19 = ShellState::new(Settings::default());
    s19.active_page = NotchPage::Focus;
    s19.focus_sub_tab = 2;
    s19.set_expanded(true);
    s19.expand_spring.snap(1.0);
    out.push(("19-page-focus-guard", s19, 540.0, 230.0));

    // 20: Anti-PMO Streak + Tanaman Tumbuh + 15 Lencana + Kutipan
    let mut s20 = ShellState::new(Settings::default());
    s20.active_page = NotchPage::Focus;
    s20.focus_sub_tab = 1;
    s20.set_expanded(true);
    s20.expand_spring.snap(1.0);
    out.push(("20-page-focus-streak", s20, 540.0, 230.0));

    // 21: LAN Transfer HP <-> PC dengan QR Code Direct2D asli
    let mut s21 = ShellState::new(Settings::default());
    s21.active_page = NotchPage::Files;
    s21.files_sub_tab = 1;
    s21.lan_transfer_active = true;
    s21.set_expanded(true);
    s21.expand_spring.snap(1.0);
    out.push(("21-page-files-lan-qr", s21, 540.0, 230.0));

    // 22: Utilitas Notch (Snip+OCR, Color Picker, Teleprompter, Cermin)
    let mut s22 = ShellState::new(Settings::default());
    s22.active_page = NotchPage::Tools;
    s22.tools_filter = 1;
    s22.set_expanded(true);
    s22.expand_spring.snap(1.0);
    out.push(("22-page-tools-utilities", s22, 540.0, 230.0));

    // 23: Control Center & Dock Pro Suite
    let mut s23 = ShellState::new(Settings::default());
    s23.active_page = NotchPage::System;
    s23.system_sub_tab = 1;
    s23.set_expanded(true);
    s23.expand_spring.snap(1.0);
    out.push(("23-page-system-pro", s23, 540.0, 230.0));

    // 26: Inline Input Modal (ketik langsung domain blokir di Focus Guard)
    let mut s26 = ShellState::new(Settings::default());
    s26.active_page = NotchPage::Focus;
    s26.focus_sub_tab = 2;
    s26.inline_input = Some(InlineInputState {
        mode: InlineInputMode::GuardAddDomain,
        text: "reddit.com".to_string(),
    });
    s26.set_expanded(true);
    s26.expand_spring.snap(1.0);
    out.push(("26-inline-input-guard", s26, 540.0, 230.0));

    // 36: Notch Launcher Berikon + Paginasi + Tombol Atur Pin
    let mut s36 = ShellState::new(Settings::default());
    s36.active_page = NotchPage::Tools;
    s36.tools_filter = 4;
    s36.set_expanded(true);
    s36.expand_spring.snap(1.0);
    out.push(("36-page-tools-launcher", s36, 540.0, 230.0));

    // 40: Gaya UI Notif 1 — InlineMinimal ("Menyatu") · ThinNotch · Waktu Salat Maghrib
    let mut s40 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        notif_ui_style: NotifUiStyle::InlineMinimal,
        ..Settings::default()
    });
    s40.music_playing = false;
    s40.companion.trigger_prayer_reminder(
        notch_core::prayer::PrayerName::Maghrib,
        17 * 60 + 58,
        None,
        notch_core::settings::Language::Id,
        true,
    );
    s40.companion.speech_spring.snap(1.0);
    s40.companion.speech_reveal = 1.0;
    out.push(("40-notif-style-1-inline", s40, 440.0, 64.0));

    // 41: Gaya UI Notif 2 — SideWing ("Sayap") · ThinNotch utuh + sayap kanan "Hi! Malam"
    let mut s41 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        notif_ui_style: NotifUiStyle::SideWing,
        ..Settings::default()
    });
    s41.music_playing = false;
    s41.mic_active = false;
    s41.companion.trigger_greeting(
        chrono::NaiveTime::from_hms_opt(19, 46, 0).unwrap(),
        notch_core::settings::Language::Id,
    );
    s41.companion.speech_spring.snap(1.0);
    s41.companion.speech_reveal = 1.0;
    out.push(("41-notif-style-2-wing", s41, 560.0, 64.0));

    // 42: Gaya UI Notif 3 — MicroWhisper ("Mikro") · ThinNotch · Kondisi Mengetik
    let mut s42 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        notif_ui_style: NotifUiStyle::MicroWhisper,
        ..Settings::default()
    });
    s42.music_playing = false;
    s42.companion.trigger_typing_care(notch_core::settings::Language::Id);
    s42.companion.speech_spring.snap(1.0);
    s42.companion.speech_reveal = 1.0;
    out.push(("42-notif-style-3-micro", s42, 420.0, 64.0));

    // 43: Gaya UI Notif 4 — SplitPill ("Terpisah") · ThinNotch · Kondisi Musik | Jam asli tetap tampil
    let mut s43 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        notif_ui_style: NotifUiStyle::SplitPill,
        ..Settings::default()
    });
    s43.companion.trigger_music_whisper("Langit di Balik Jendela");
    s43.companion.speech_spring.snap(1.0);
    s43.companion.speech_reveal = 1.0;
    out.push(("43-notif-style-4-split", s43, 460.0, 64.0));

    // 44: Gaya UI Notif 5 — PulseDot ("Titik") · ThinNotch · Waktu Salat ultra-minimalis
    let mut s44 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        notif_ui_style: NotifUiStyle::PulseDot,
        ..Settings::default()
    });
    s44.music_playing = false;
    s44.companion.trigger_prayer_reminder(
        notch_core::prayer::PrayerName::Maghrib,
        17 * 60 + 58,
        None,
        notch_core::settings::Language::Id,
        true,
    );
    s44.companion.speech_spring.snap(1.0);
    s44.companion.speech_reveal = 1.0;
    out.push(("44-notif-style-5-dot", s44, 440.0, 64.0));

    // 46: Living Idle — Ekspresi Wink & Napas Rim OLED Cyan saat Scrolling Santai
    let mut s46 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        ..Settings::default()
    });
    s46.music_playing = false;
    s46.mic_active = false;
    s46.companion.activity = notch_core::companion::ActivityContext::Scrolling;
    s46.companion.expression = notch_core::companion::EyeExpression::Wink;
    s46.companion.breath_phase = 1.4;
    s46.companion.gaze_x = 0.8;
    out.push(("46-living-idle-wink-scroll", s46, 360.0, 60.0));

    // 47: Living Idle — Mengantuk (Sleepy + partikel z lembut melayang) saat lama diam
    let mut s47 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        ..Settings::default()
    });
    s47.music_playing = false;
    s47.mic_active = false;
    s47.companion.activity = notch_core::companion::ActivityContext::IdleAway;
    s47.companion.expression = notch_core::companion::EyeExpression::Sleepy;
    s47.companion.drowsy_level = 0.85;
    s47.companion.sleep_z_phase = 0.48;
    s47.companion.breath_phase = 1.5;
    out.push(("47-living-idle-sleepy-z", s47, 360.0, 60.0));

    // 49: Garis Cahaya Bloom Hijau ala Glass Island saat Beat Lagu Tinggi (memanjang equalizer ~382x8 @ y=0)
    let mut s49 = ShellState::new(Settings {
        shape: NotchShape::Minimal,
        hidden_to_line: true,
        ..Settings::default()
    });
    s49.bloom_beat_level = 0.92;
    s49.bloom_beat_alpha = 0.94;
    s49.companion.breath_phase = 1.5;
    out.push(("49-bloom-green-beat-high", s49, 460.0, 48.0));

    // 50: Transisi Auto-Idle Bloom (morph pertengahan kapsul OLED -> Garis Bloom Glass Island)
    let mut s50 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        ..Settings::default()
    });
    s50.music_playing = false;
    s50.idle_bloom_active = true;
    s50.idle_bloom_spring.snap(0.52);
    s50.bloom_beat_level = 0.40;
    s50.bloom_beat_alpha = 0.65;
    s50.companion.breath_phase = 1.2;
    out.push(("50-auto-bloom-morph-mid", s50, 440.0, 60.0));

    // 51: Animasi Startup Cursive `"hello"` ala Aya Notch (372x46 DIP, progres 100%)
    let mut s51 = ShellState::new(Settings::default());
    s51.music_playing = false;
    s51.intro_hello.start();
    s51.intro_hello.elapsed_ms = 3_600;
    out.push(("51-aya-intro-hello", s51, 460.0, 72.0));

    // 52: Center-Stage `IdleEyes` + Senyum `^ ^` "Hai!" khas Aya Notch (kunjungan ke-3)
    let mut s52 = ShellState::new(Settings::default());
    s52.music_playing = false;
    s52.center_eyes.trigger_now(true);
    s52.center_eyes.elapsed_ms = 1_650;
    out.push(("52-aya-center-eyes-hai", s52, 360.0, 64.0));

    // 53: Popup Notifikasi Windows Nyata di Kapsul Idle (tetap muncul meski Banner Win mati)
    let mut s53 = ShellState::new(Settings {
        hide_windows_banners: true,
        notif_windows_enabled: true,
        ..Settings::default()
    });
    s53.music_playing = false;
    s53.companion
        .trigger_windows_notif("WhatsApp", "Rina", "File desain sudah beres ya!");
    s53.companion.speech_spring.snap(1.0);
    s53.companion.speech_reveal = 1.0;
    out.push(("53-windows-notif-popup-idle", s53, 440.0, 64.0));

    // 54: Halaman Pusat Notifikasi Windows Pro (Filter Semua/Belum/Pesan/Sistem + daftar real)
    let mut s54 = ShellState::new(Settings {
        last_page: NotchPage::Tools,
        hide_windows_banners: true,
        ..Settings::default()
    });
    s54.set_expanded(true);
    s54.expand_spring.snap(1.0);
    s54.tools_filter = 0;
    s54.on_windows_notifications(Vec::new(), true);
    s54.on_windows_notifications(
        vec![
            notch_core::notifications::WindowsNotificationItem {
                id: 901,
                app_id: "5319275A.WhatsAppDesktop!App".into(),
                app_name: "WhatsApp".into(),
                title: "Rina".into(),
                body: "File desain sudah beres ya!".into(),
                arrival_unix_ms: 1_795_726_018_000,
                category: notch_core::notifications::WindowsNotifCategory::Message,
                unread: true,
            },
            notch_core::notifications::WindowsNotificationItem {
                id: 902,
                app_id: "com.squirrel.Discord.Discord".into(),
                app_name: "Discord".into(),
                title: "Tim Dev".into(),
                body: "Build rilis hijau 100%".into(),
                arrival_unix_ms: 1_795_726_000_000,
                category: notch_core::notifications::WindowsNotifCategory::Message,
                unread: true,
            },
        ],
        false,
    );
    s54.companion.dismiss_speech();
    s54.companion.speech_spring.snap(0.0);
    out.push(("54-windows-notif-center-pro", s54, 520.0, 232.0));

    // 55: Live Lyrics Ticker di Kapsul Idle ala Aya Notch Pro
    let mut s55 = ShellState::new(Settings {
        idle_lyrics_enabled: true,
        ..Settings::default()
    });
    s55.music_playing = true;
    s55.music_position_ms = 62_000;
    s55.lyric_slide.slide_t = 1.0;
    out.push(("55-live-lyrics-idle-ticker", s55, 440.0, 64.0));

    // 56: Utilitas + Strip Color Picker Pro (HEX/RGB/WCAG Aa + 5 warna terakhir)
    let mut s56 = ShellState::new(Settings {
        last_page: NotchPage::Tools,
        ..Settings::default()
    });
    s56.set_expanded(true);
    s56.expand_spring.snap(1.0);
    s56.tools_filter = 1;
    s56.record_picked_color("#004FF5");
    out.push(("56-tools-color-pro-bar", s56, 520.0, 232.0));

    // 57: Notif Pesan Panjang Melebar Adaptif + Bloom Tepi Hijau WhatsApp (#25D366)
    let mut s57 = ShellState::new(Settings {
        shape: NotchShape::ThinNotch,
        notif_edge_bloom_enabled: true,
        notif_edge_bloom_intensity: 85,
        ..Settings::default()
    });
    s57.music_playing = false;
    s57.companion.trigger_windows_notif_with_brand(
        "WhatsApp",
        "5319275A.WhatsAppDesktop!App",
        "Rina",
        "Presentasi proyek sudah siap, silakan cek lampiran revisi final!",
    );
    s57.companion.speech_spring.snap(1.0);
    s57.companion.speech_reveal = 1.0;
    s57.companion.breath_phase = 1.1;
    out.push(("57-notif-wide-whatsapp-bloom", s57, 620.0, 72.0));

    // 58: Transisi Buka Menu GPU Dynamic Island Morph (pertengahan t=0.48, 0 double-shell)
    let mut s58 = ShellState::new(Settings::default());
    s58.set_expanded(true);
    s58.expand_spring.snap(0.48);
    s58.expand_spring.velocity = 1.6;
    out.push(("58-expand-morph-mid-transition", s58, 540.0, 240.0));

    // 59: Efek Hover Interaktif (micro-lift + halo glow + luminous rim) saat kursor menyentuh tombol menu
    let mut s59 = ShellState::new(Settings {
        last_page: NotchPage::Tools,
        ..Settings::default()
    });
    s59.set_expanded(true);
    s59.expand_spring.snap(1.0);
    s59.tools_filter = 1;
    s59.hovered_action = Some(UiAction::SelectToolsFilter(0));
    s59.hover_anim_t = 1.0;
    out.push(("59-menu-hover-glow-fx", s59, 540.0, 232.0));

    // 60: Halaman Musik Mode Lirik Sinkron Pro (3 baris + badge status + kontrol offset -0.5s/+0.5s/reload)
    let mut s60 = ShellState::new(Settings {
        last_page: NotchPage::Music,
        idle_lyrics_enabled: true,
        ..Settings::default()
    });
    s60.set_expanded(true);
    s60.expand_spring.snap(1.0);
    s60.music_playing = true;
    s60.music_show_lyrics = true;
    s60.music_position_ms = 61_000;
    s60.lyrics_status = notch_core::navigation::LyricsLoadStatus::Synced;
    s60.lyrics_offset_ms = 500;
    s60.lyrics_lines = vec![
        notch_core::navigation::LyricLine {
            at_ms: 42_000,
            text: "Langit senja di balik jendela kamar".into(),
        },
        notch_core::navigation::LyricLine {
            at_ms: 60_000,
            text: "Menjaga tenang di tengah ramai kota".into(),
        },
        notch_core::navigation::LyricLine {
            at_ms: 78_000,
            text: "Menyambut malam dengan langkah ringan".into(),
        },
    ];
    out.push(("60-music-synced-lyrics-pro", s60, 540.0, 232.0));

    // 61: Halaman Berkas Pro — Rak Multi-File (4 berkas + pager + salin CF_HDROP) & Riwayat Copy Campuran (File + Teks)
    let mut s61 = ShellState::new(Settings {
        last_page: NotchPage::Files,
        ..Settings::default()
    });
    s61.set_expanded(true);
    s61.expand_spring.snap(1.0);
    s61.shelf.items = vec![
        notch_core::calendar_id::ShelfEntry {
            name: "Proposal_Final_2026.pdf".into(),
            path: "C:\\Docs\\Proposal_Final_2026.pdf".into(),
            size_bytes: 2_450_000,
        },
        notch_core::calendar_id::ShelfEntry {
            name: "Mockup_Notch_v3.png".into(),
            path: "C:\\Docs\\Mockup_Notch_v3.png".into(),
            size_bytes: 840_000,
        },
        notch_core::calendar_id::ShelfEntry {
            name: "Catatan_Rapat.txt".into(),
            path: "C:\\Docs\\Catatan_Rapat.txt".into(),
            size_bytes: 4_200,
        },
        notch_core::calendar_id::ShelfEntry {
            name: "Aset_Ikon.zip".into(),
            path: "C:\\Docs\\Aset_Ikon.zip".into(),
            size_bytes: 12_800_000,
        },
    ];
    s61.clipboard.push_text("https://github.com/FenomanSKY".into());
    s61.clipboard.push_files(vec![
        "C:\\Docs\\Lampiran_A.pdf".into(),
        "C:\\Docs\\Lampiran_B.png".into(),
    ]);
    s61.clipboard.push_text("Kirim revisi sebelum jam 17:00 WIB".into());
    s61.clipboard.push_files(vec!["C:\\Docs\\Invoice_Des.pdf".into()]);
    out.push(("61-page-files-multi-clip-pro", s61, 540.0, 232.0));

    // 62: Halaman Berkas saat Drop Tray Armed + Kartu Kanan Tab Unduhan Live
    let mut s62 = ShellState::new(Settings {
        last_page: NotchPage::Files,
        ..Settings::default()
    });
    s62.set_expanded(true);
    s62.expand_spring.snap(1.0);
    s62.drop_tray_armed = true;
    s62.files_right_tab = 1;
    s62.downloads = vec![
        notch_core::navigation::DownloadStatusItem {
            name: "Ubuntu-24.04.iso.crdownload".into(),
            size_bytes: 1_840_000_000,
            active: true,
        },
        notch_core::navigation::DownloadStatusItem {
            name: "Installer-SDK.msi".into(),
            size_bytes: 94_000_000,
            active: false,
        },
    ];
    out.push(("62-page-files-drop-armed", s62, 540.0, 232.0));

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_warp_renders_all_14_scenarios_with_zero_overlap_and_clean_alpha() {
        let dir = std::env::temp_dir().join("macbook_notch_v2_warp_qa");
        let reports = render_all_qa_snapshots(&dir).expect("WARP QA snapshot suite");
        assert_eq!(reports.len(), 124, "62 scenarios x 2 DPI (100% & 150%)");

        for rep in &reports {
            assert!(
                !rep.hit_overlap,
                "Hit-rect overlap detected in {}",
                rep.name
            );
            assert!(
                rep.audit.non_transparent_pixels > 200,
                "Rendered empty image in {}",
                rep.name
            );
            let is_opaque_surface = rep.name.contains("settings-")
                || rep.name.contains("topbar-macos")
                || rep.name.contains("launchpad-fullscreen")
                || rep.name.contains("snip-region-overlay")
                || rep.name.contains("color-loupe-overlay");
            if !is_opaque_surface {
                assert_eq!(
                    rep.audit.corner_max_alpha, 0,
                    "Alpha leak at bottom corners of {}",
                    rep.name
                );
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
