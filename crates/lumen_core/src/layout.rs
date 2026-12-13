// [Diubah oleh Gemini - 2026-12-12] Solver geometri murni (+ Garis Bloom tepi atas identik Glass Island: 220x8 DIP @ y=0, memanjang simetris 220..396 DIP mengikuti beat)

use crate::bloom::{BLOOM_BASE_WIDTH_DIP, BLOOM_EXTEND_RATIO, BLOOM_HEIGHT_DIP};
use crate::settings::{
    HorizontalAnchor, NavBarStyle, NookSlotConfig, NotchPage, NotchShape, Settings, NOOK_MAX_CELLS,
    NOOK_MAX_SLOTS,
};

/// Persegi panjang koordinat logis (DIP).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn center_y(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn overlaps(self, other: Self) -> bool {
        const EPS: f32 = 0.01;
        self.x + EPS < other.right()
            && self.right() > other.x + EPS
            && self.y + EPS < other.bottom()
            && self.bottom() > other.y + EPS
    }

    pub fn inset(self, pad: f32) -> Self {
        Self {
            x: self.x + pad,
            y: self.y + pad,
            w: (self.w - 2.0 * pad).max(0.0),
            h: (self.h - 2.0 * pad).max(0.0),
        }
    }

    pub fn translate(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
}

/// Geometri idle kapsul / garis bloom / notch ganda.
#[derive(Debug, Clone, PartialEq)]
pub struct IdleGeometry {
    pub primary: RectF,
    /// Diisi hanya ketika `NotchShape::DualNotch`.
    pub secondary: Option<RectF>,
    pub corner_radius: f32,
    /// Radius kuping cekung atas (non-nol hanya untuk `Attached`).
    pub concave_ear_radius: f32,
    pub slot_left: RectF,
    pub slot_center: RectF,
    pub slot_right: RectF,
}

/// Geometri panel terbuka ala Aya Notch (pulau hitam membulat kompak + bar status atas + panah `<`/`>` + nav bawah).
#[derive(Debug, Clone, PartialEq)]
pub struct ExpandedGeometry {
    pub shell: RectF,
    pub corner_radius: f32,
    pub header: RectF,
    pub footer: RectF,
    pub btn_prev: RectF,
    pub btn_next: RectF,
    pub nav_tabs: Vec<(NotchPage, RectF)>,
    pub btn_hide_line: RectF,
    pub btn_pin: RectF,
    pub btn_palette: RectF,
    pub btn_settings: RectF,
    pub content: RectF,
    /// Slot Nook 5-kolom (29 sel) di dalam `content` saat mode lebar aktif.
    pub nook_slots: Vec<RectF>,
    pub is_wide: bool,
}

/// Geometri jendela Settings native 2 kolom.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsLayout {
    pub sidebar: RectF,
    pub sidebar_items: Vec<RectF>,
    pub preview_banner: RectF,
    pub body: RectF,
}

/// Geometri Command Palette (`Ctrl+K`).
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteLayout {
    pub shell: RectF,
    pub search_bar: RectF,
    pub results: Vec<RectF>,
}

/// Menghitung kotak Nook (maks 5 slot, 29 sel) tanpa pernah melampaui batas atau saling tumpang tindih.
pub fn solve_nook_slots(bounds: RectF, slots: &[NookSlotConfig], gap: f32) -> Vec<RectF> {
    let mut weights: Vec<u8> = Vec::with_capacity(NOOK_MAX_SLOTS);
    let mut remaining = NOOK_MAX_CELLS;
    for slot in slots.iter().take(NOOK_MAX_SLOTS) {
        if slot.cells == 0 || remaining == 0 {
            continue;
        }
        let w = slot.cells.min(remaining);
        remaining = remaining.saturating_sub(w);
        weights.push(w);
    }
    if weights.is_empty() {
        return Vec::new();
    }

    let total_cells: f32 = weights.iter().map(|&c| f32::from(c)).sum::<f32>().max(1.0);
    let total_gap = gap * (weights.len().saturating_sub(1) as f32);
    let usable_w = (bounds.w - total_gap).max(0.0);

    let mut cursor_x = bounds.x;
    weights
        .into_iter()
        .map(|cells| {
            let w = usable_w * (f32::from(cells) / total_cells);
            let rect = RectF::new(cursor_x, bounds.y, w, bounds.h);
            cursor_x += w + gap;
            rect
        })
        .collect()
}

fn anchor_x(canvas_w: f32, item_w: f32, anchor: HorizontalAnchor, margin: f32) -> f32 {
    match anchor {
        HorizontalAnchor::Left => margin,
        HorizontalAnchor::Center => (canvas_w - item_w) * 0.5,
        HorizontalAnchor::Right => (canvas_w - item_w - margin).max(margin),
    }
}

/// Geometri dasar Garis Bloom tepi atas saat diam (identik Glass Island `IdleStyle::Glowline`: `220x8 DIP` menempel di `y = 0`).
pub fn solve_bloom_base_rect(canvas_w: f32, settings: &Settings) -> RectF {
    let scale = f32::from(settings.scale_percent) / 100.0;
    let w = (BLOOM_BASE_WIDTH_DIP * scale).min((canvas_w - 24.0).max(120.0));
    let h = BLOOM_HEIGHT_DIP * scale;
    let x = anchor_x(canvas_w, w, settings.anchor, 12.0 * scale);
    RectF::new(x, 0.0, w, h)
}

/// Geometri Garis Bloom aktif mengikuti beat (identik Glass Island `beat_visual.rs`: `220 DIP` memanjang simetris hingga `396 DIP` pada `reach = 1.0`, tinggi `8 DIP`, menempel di `y = 0`).
pub fn solve_bloom_line_rect(canvas_w: f32, settings: &Settings, beat_reach: f32) -> RectF {
    let base = solve_bloom_base_rect(canvas_w, settings);
    let reach = beat_reach.clamp(0.0, 1.0);
    let max_w = (canvas_w - 16.0).max(base.w);
    let w = (base.w * (1.0 + BLOOM_EXTEND_RATIO * reach)).min(max_w);
    let x = match settings.anchor {
        HorizontalAnchor::Center => {
            (base.center_x() - w * 0.5).clamp(8.0, (canvas_w - w - 8.0).max(8.0))
        }
        HorizontalAnchor::Left => base.x,
        HorizontalAnchor::Right => (base.right() - w).max(8.0),
    };
    RectF::new(x, 0.0, w, base.h)
}

/// Menghitung geometri state Idle untuk seluruh 5 bentuk (termasuk `hidden_to_line` -> Garis Bloom).
pub fn solve_idle_geometry(
    canvas_w: f32,
    settings: &Settings,
    live_wings_active: bool,
    beat_boost: f32,
) -> IdleGeometry {
    let scale = f32::from(settings.scale_percent) / 100.0;
    let shape = settings.effective_shape();
    let boost = beat_boost.clamp(0.0, 1.0);

    let (w, h, y, radius, ear, secondary) = match shape {
        NotchShape::Floating => {
            let base_w = if live_wings_active { 236.0 } else { 190.0 };
            let w = (base_w + boost * 12.0) * scale;
            let h = 34.0 * scale;
            let y = 6.0 * scale;
            (w, h, y, h * 0.5, 0.0, None)
        }
        NotchShape::Attached => {
            let base_w = if live_wings_active { 296.0 } else { 196.0 };
            let w = (base_w + boost * 10.0) * scale;
            let h = 34.0 * scale;
            (w, h, 0.0, 14.0 * scale, 10.0 * scale, None)
        }
        NotchShape::Minimal => {
            let r = solve_bloom_line_rect(canvas_w, settings, boost);
            return build_idle_slots(r, None, 0.0, 0.0, scale);
        }
        NotchShape::DualNotch => {
            let main_w = 176.0 * scale;
            let aux_w = 104.0 * scale;
            let gap = 10.0 * scale;
            let total = main_w + gap + aux_w;
            let x0 = anchor_x(canvas_w, total, settings.anchor, 16.0 * scale);
            let h = 34.0 * scale;
            let y = 8.0 * scale;
            let sec = RectF::new(x0 + main_w + gap, y, aux_w, h);
            return build_idle_slots(
                RectF::new(x0, y, main_w, h),
                Some(sec),
                h * 0.5,
                0.0,
                scale,
            );
        }
        NotchShape::ThinNotch => {
            let w = (224.0 + boost * 10.0) * scale;
            let h = 24.0 * scale;
            (w, h, 4.0 * scale, h * 0.5, 0.0, None)
        }
    };

    let x = anchor_x(canvas_w, w, settings.anchor, 16.0 * scale);
    build_idle_slots(RectF::new(x, y, w, h), secondary, radius, ear, scale)
}

fn build_idle_slots(
    primary: RectF,
    secondary: Option<RectF>,
    corner_radius: f32,
    concave_ear_radius: f32,
    scale: f32,
) -> IdleGeometry {
    let pad_x = (11.0 * scale).min(primary.w * 0.10);
    let inner = RectF::new(
        primary.x + pad_x,
        primary.y,
        (primary.w - 2.0 * pad_x).max(0.0),
        primary.h,
    );
    let gap = 4.0 * scale;
    let avail = (inner.w - 2.0 * gap).max(0.0);
    let left_w = avail * 0.37;
    let center_w = avail * 0.35;
    let right_w = (avail - left_w - center_w).max(0.0);

    IdleGeometry {
        primary,
        secondary,
        corner_radius,
        concave_ear_radius,
        slot_left: RectF::new(inner.x, inner.y, left_w, inner.h),
        slot_center: RectF::new(inner.x + left_w + gap, inner.y, center_w, inner.h),
        slot_right: RectF::new(inner.x + left_w + center_w + 2.0 * gap, inner.y, right_w, inner.h),
    }
}

/// Menghitung geometri panel terbuka bergaya Aya Notch kompak (472x192 dip) atau mode Nook lebar (720x218 dip).
pub fn solve_expanded_geometry(canvas_w: f32, settings: &Settings) -> ExpandedGeometry {
    let scale = f32::from(settings.scale_percent) / 100.0;
    let is_wide = settings.nook_wide;
    let max_w = (canvas_w - 24.0).max(420.0);
    let base_w = if is_wide { 720.0 } else { 472.0 };
    let base_h = if is_wide { 218.0 } else { 192.0 };
    let shell_w = (base_w * scale).min(max_w);
    let shell_h = (base_h * scale).min(296.0);
    let top_y = match settings.effective_shape() {
        NotchShape::Attached | NotchShape::Minimal => 0.0,
        _ => 6.0 * scale,
    };
    let shell_x = anchor_x(canvas_w, shell_w, settings.anchor, 12.0);
    let shell = RectF::new(shell_x, top_y, shell_w, shell_h);

    let header_h = 24.0 * scale;
    let pad_x = 18.0 * scale;
    let header = RectF::new(
        shell.x + pad_x,
        shell.y + 8.0 * scale,
        (shell.w - 2.0 * pad_x).max(120.0),
        header_h,
    );

    // Kanan bar status atas: [Hide-to-Line] [Wide/Pin] [Settings] [Ctrl+K Badge]
    let btn_sz = 20.0 * scale;
    let btn_gap = 5.0 * scale;
    let btn_y = header.y + (header.h - btn_sz) * 0.5;
    let palette_x = header.right() - btn_sz;
    let settings_x = palette_x - btn_gap - btn_sz;
    let pin_x = settings_x - btn_gap - btn_sz;
    let hide_x = pin_x - btn_gap - btn_sz;

    let btn_palette = RectF::new(palette_x, btn_y, btn_sz, btn_sz);
    let btn_settings = RectF::new(settings_x, btn_y, btn_sz, btn_sz);
    let btn_pin = RectF::new(pin_x, btn_y, btn_sz, btn_sz);
    let btn_hide_line = RectF::new(hide_x, btn_y, btn_sz, btn_sz);

    // Bar navigasi bawah (gaya Ikon Aya atau Titik Minimal)
    let footer_h = 24.0 * scale;
    let footer = RectF::new(
        shell.x + 24.0 * scale,
        shell.bottom() - footer_h - 6.0 * scale,
        (shell.w - 48.0 * scale).max(120.0),
        footer_h,
    );

    let pages = if settings.visible_pages.is_empty() {
        &NotchPage::ALL[..1]
    } else {
        &settings.visible_pages[..]
    };
    let count = pages.len();
    let (item_w, item_gap) = match settings.nav_style {
        NavBarStyle::Icons => (24.0 * scale, 10.0 * scale),
        NavBarStyle::Dots => (18.0 * scale, 4.0 * scale),
    };
    let raw_total = (count as f32) * item_w + (count.saturating_sub(1) as f32) * item_gap;
    let (eff_w, eff_gap) = if raw_total > footer.w {
        let gap = 3.0 * scale;
        let w = ((footer.w - gap * (count.saturating_sub(1) as f32)) / (count as f32)).max(12.0);
        (w, gap)
    } else {
        (item_w, item_gap)
    };
    let total_w = (count as f32) * eff_w + (count.saturating_sub(1) as f32) * eff_gap;
    let mut tx = footer.center_x() - total_w * 0.5;
    let nav_h = (22.0 * scale).min(footer.h);
    let nav_y = footer.center_y() - nav_h * 0.5;
    let mut nav_tabs = Vec::with_capacity(count);
    for &page in pages {
        nav_tabs.push((page, RectF::new(tx, nav_y, eff_w, nav_h)));
        tx += eff_w + eff_gap;
    }

    // Area konten tengah & panah navigasi kiri/kanan `<` `>` di margin luar konten (dijamin 0-overlap)
    let side_pad = 24.0 * scale;
    let content_y = header.bottom() + 6.0 * scale;
    let content_h = (footer.y - 6.0 * scale - content_y).max(60.0);
    let content = RectF::new(
        shell.x + side_pad,
        content_y,
        (shell.w - 2.0 * side_pad).max(160.0),
        content_h,
    );

    let arrow_sz = 16.0 * scale;
    let arrow_y = content.center_y() - arrow_sz * 0.5;
    let btn_prev = RectF::new(shell.x + 5.0 * scale, arrow_y, arrow_sz, arrow_sz);
    let btn_next = RectF::new(shell.right() - 5.0 * scale - arrow_sz, arrow_y, arrow_sz, arrow_sz);

    let nook_slots = solve_nook_slots(content, &settings.nook_slots, 8.0 * scale);

    ExpandedGeometry {
        shell,
        corner_radius: (if is_wide { 26.0 } else { 28.0 }) * scale,
        header,
        footer,
        btn_prev,
        btn_next,
        nav_tabs,
        btn_hide_line,
        btn_pin,
        btn_palette,
        btn_settings,
        content,
        nook_slots,
        is_wide,
    }
}

/// Menghitung tata letak jendela Settings native 2 kolom.
pub fn solve_settings_layout(width: f32, height: f32, tab_count: usize) -> SettingsLayout {
    let pad = 16.0;
    let sidebar_w = (width * 0.26).clamp(160.0, 210.0);
    let sidebar = RectF::new(pad, pad, sidebar_w, (height - 2.0 * pad).max(120.0));
    let item_h = 34.0;
    let item_gap = 5.0;
    let mut sidebar_items = Vec::with_capacity(tab_count);
    for i in 0..tab_count {
        sidebar_items.push(RectF::new(
            sidebar.x + 8.0,
            sidebar.y + 44.0 + (i as f32) * (item_h + item_gap),
            (sidebar.w - 16.0).max(80.0),
            item_h,
        ));
    }

    let right_x = sidebar.right() + 16.0;
    let right_w = (width - right_x - pad).max(200.0);
    let preview_banner = RectF::new(right_x, pad, right_w, 96.0);
    let body_y = preview_banner.bottom() + 12.0;
    let body = RectF::new(
        right_x,
        body_y,
        right_w,
        (height - body_y - pad).max(120.0),
    );

    SettingsLayout {
        sidebar,
        sidebar_items,
        preview_banner,
        body,
    }
}

/// Menghitung tata letak Command Palette (`Ctrl+K`).
pub fn solve_palette_layout(width: f32, height: f32, result_count: usize) -> PaletteLayout {
    let shell = RectF::new(0.0, 0.0, width, height);
    let pad = 14.0;
    let search_bar = RectF::new(pad, pad, (width - 2.0 * pad).max(120.0), 42.0);
    let row_h = 36.0;
    let gap = 4.0;
    let mut results = Vec::with_capacity(result_count);
    let mut y = search_bar.bottom() + 10.0;
    for _ in 0..result_count {
        if y + row_h > height - pad {
            break;
        }
        results.push(RectF::new(pad, y, search_bar.w, row_h));
        y += row_h + gap;
    }
    PaletteLayout {
        shell,
        search_bar,
        results,
    }
}

/// Memeriksa tidak ada dua kotak dalam daftar yang saling bertumpukan.
pub fn has_any_overlap(rects: &[RectF]) -> bool {
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            if rects[i].overlaps(rects[j]) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nook_slots_have_zero_overlap_and_fit_within_bounds() {
        let bounds = RectF::new(20.0, 60.0, 680.0, 160.0);
        let cfg = Settings::default();
        let rects = solve_nook_slots(bounds, &cfg.nook_slots, 8.0);
        assert_eq!(rects.len(), 5);
        assert!(!has_any_overlap(&rects));
        for r in &rects {
            assert!(r.x >= bounds.x - 0.01);
            assert!(r.right() <= bounds.right() + 0.01);
            assert!(r.w > 40.0);
        }
    }

    #[test]
    fn all_shapes_and_scales_have_zero_overlap_across_resolutions() {
        for &canvas_w in &[1280.0_f32, 1920.0, 2560.0] {
            for &scale in &[100_u16, 115, 130, 150] {
                for &shape in &NotchShape::ALL {
                    let cfg = Settings {
                        shape,
                        scale_percent: scale,
                        ..Settings::default()
                    };

                    let idle = solve_idle_geometry(canvas_w, &cfg, true, 0.5);
                    assert!(
                        !has_any_overlap(&[idle.slot_left, idle.slot_center, idle.slot_right]),
                        "Idle slots overlap on w={canvas_w} scale={scale} shape={shape:?}"
                    );
                    if let Some(sec) = idle.secondary {
                        assert!(!idle.primary.overlaps(sec));
                    }

                    let exp = solve_expanded_geometry(canvas_w, &cfg);
                    let mut all_controls: Vec<RectF> =
                        exp.nav_tabs.iter().map(|(_, r)| *r).collect();
                    all_controls.push(exp.btn_hide_line);
                    all_controls.push(exp.btn_pin);
                    all_controls.push(exp.btn_palette);
                    all_controls.push(exp.btn_settings);
                    all_controls.push(exp.btn_prev);
                    all_controls.push(exp.btn_next);
                    all_controls.push(exp.content);
                    assert!(
                        !has_any_overlap(&all_controls),
                        "Expanded controls overlap on w={canvas_w} scale={scale} shape={shape:?}"
                    );
                    assert!(
                        !has_any_overlap(&exp.nook_slots),
                        "Nook slots overlap on w={canvas_w} scale={scale} shape={shape:?}"
                    );
                    assert!(
                        exp.shell.right() <= canvas_w + 0.01,
                        "Expanded shell overflows canvas on w={canvas_w} scale={scale}"
                    );
                }
            }
        }
    }

    #[test]
    fn settings_and_palette_layouts_have_zero_overlap() {
        let s = solve_settings_layout(760.0, 520.0, 5);
        assert!(!s.sidebar.overlaps(s.preview_banner));
        assert!(!s.sidebar.overlaps(s.body));
        assert!(!s.preview_banner.overlaps(s.body));
        assert!(!has_any_overlap(&s.sidebar_items));

        let p = solve_palette_layout(540.0, 340.0, 6);
        let mut all = vec![p.search_bar];
        all.extend_from_slice(&p.results);
        assert!(!has_any_overlap(&all));
    }

    #[test]
    fn bloom_line_matches_glass_island_top_edge_and_equalizer_extension() {
        let cfg = Settings {
            shape: NotchShape::Minimal,
            scale_percent: 100,
            ..Settings::default()
        };
        let idle = solve_bloom_line_rect(840.0, &cfg, 0.0);
        let full = solve_bloom_line_rect(840.0, &cfg, 1.0);
        assert_eq!(idle.y, 0.0, "Garis bloom harus menempel rapat di tepi atas y=0");
        assert!((idle.w - 220.0).abs() < 0.01);
        assert!((idle.h - 8.0).abs() < 0.01);
        assert_eq!(full.y, 0.0);
        assert!(
            (full.w - 396.0).abs() < 0.01,
            "Reach penuh 1.8x = 396 DIP, got {}",
            full.w
        );
        assert!(
            (idle.center_x() - full.center_x()).abs() < 0.01,
            "Peregangan equalizer harus simetris dari titik tengah"
        );
    }
}
