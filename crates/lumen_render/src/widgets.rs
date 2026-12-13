// [Diubah oleh Gemini - 2026-12-12] Primitif widget Direct2D bergaya Aya Notch + Efek Hover Taktil Global (micro-lift, sheen, luminous rim, halo) di seluruh tombol & menu

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use lumen_core::layout::{has_any_overlap, RectF};
use lumen_core::navigation::UiAction;
use lumen_core::theme::{Rgba, ThemePalette};

/// Target interaktif yang dicatat setiap frame agar klik/hover presisi 1:1 dengan hasil render.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitTarget {
    pub rect: RectF,
    pub action: UiAction,
}

#[derive(Debug, Default, Clone)]
pub struct HitMap {
    pub items: Vec<HitTarget>,
    /// Aksi yang sedang disentuh kursor pada frame ini (otomatis memberi efek hover ke SEMUA widget).
    pub hovered: Option<UiAction>,
    /// Faktor animasi hover halus (`0.0..=1.0`, ease-out cubic ~110 ms).
    pub hover_t: f32,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn set_hover_state(&mut self, hovered: Option<UiAction>, hover_t: f32) {
        self.hovered = hovered;
        let t = hover_t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        self.hover_t = 1.0 - inv * inv * inv;
    }

    #[inline]
    pub fn is_hovered(&self, action: UiAction) -> bool {
        self.hovered == Some(action)
    }

    #[inline]
    pub fn hover_factor(&self, action: UiAction) -> f32 {
        if self.hovered == Some(action) {
            self.hover_t.max(0.25)
        } else {
            0.0
        }
    }

    pub fn push(&mut self, rect: RectF, action: UiAction) {
        self.items.push(HitTarget { rect, action });
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<UiAction> {
        self.items
            .iter()
            .rev()
            .find(|t| t.rect.contains(x, y))
            .map(|t| t.action)
    }

    pub fn has_overlap(&self) -> bool {
        let rects: Vec<RectF> = self.items.iter().map(|t| t.rect).collect();
        has_any_overlap(&rects)
    }
}

#[inline]
fn inflate_rect(r: RectF, pad: f32) -> RectF {
    RectF::new(r.x - pad, r.y - pad, r.w + pad * 2.0, r.h + pad * 2.0)
}

/// Menggambar kartu modul datar bergaya Aya Notch dengan efek hover luminous rim & micro-glow saat disentuh kursor.
pub fn draw_card(c: &Canvas<'_>, rect: RectF, radius: f32, p: &ThemePalette, hovered: bool) {
    if hovered {
        let glow_r = inflate_rect(rect, 1.8);
        c.fill_rounded_rect(glow_r, radius + 1.5, p.accent_blue.with_alpha(0.14));
    }
    let draw_r = if hovered { inflate_rect(rect, 0.7) } else { rect };
    let draw_rad = if hovered { radius + 0.5 } else { radius };
    c.fill_rounded_rect(
        draw_r,
        draw_rad,
        if hovered { p.card_hover_bg } else { p.card_bg },
    );
    if hovered {
        c.fill_rounded_rect(draw_r, draw_rad, Rgba::from_hex(0xFFFFFF, 0.055));
        c.stroke_rounded_rect(draw_r, draw_rad, 1.05, Rgba::from_hex(0xFFFFFF, 0.28));
    } else if p.card_border.a > 0.08 {
        c.stroke_rounded_rect(rect, radius, 0.8, p.card_border);
    }
}

/// Menggambar tombol pil teks (mendukung gaya aktif putih, biru, atau amber).
#[allow(clippy::too_many_arguments)]
pub fn draw_pill_button(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    label: &str,
    icon: Option<IconKind>,
    active: bool,
    hovered: bool,
    action: UiAction,
    p: &ThemePalette,
) {
    let is_hov = hovered || hits.is_hovered(action);
    let bg = if active {
        p.pill_active_bg
    } else if is_hov {
        p.card_hover_bg
    } else {
        p.card_bg
    };
    let fg = if active {
        p.pill_active_fg
    } else {
        p.text_primary
    };
    draw_colored_pill(c, hits, rect, label, icon, bg, fg, action);
}

/// Menggambar tombol pil dengan warna latar & teks khusus + efek hover otomatis (micro-lift, halo, frosted sheen, rim kilau).
#[allow(clippy::too_many_arguments)]
pub fn draw_colored_pill(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    label: &str,
    icon: Option<IconKind>,
    bg: Rgba,
    fg: Rgba,
    action: UiAction,
) {
    let ht = hits.hover_factor(action);
    let draw_r = if ht > 0.01 {
        let lift = 0.95 * ht;
        let glow_pad = 2.4 * ht;
        let glow_col = if bg.r + bg.g + bg.b > 0.55 {
            bg.with_alpha(0.24 * ht)
        } else {
            fg.with_alpha(0.20 * ht)
        };
        let gr = inflate_rect(rect, glow_pad);
        c.fill_rounded_rect(gr, gr.h * 0.5, glow_col);
        inflate_rect(rect, lift)
    } else {
        rect
    };
    let radius = draw_r.h * 0.5;
    c.fill_rounded_rect(draw_r, radius, bg);
    if ht > 0.01 {
        c.fill_rounded_rect(draw_r, radius, Rgba::from_hex(0xFFFFFF, 0.13 * ht));
        c.stroke_rounded_rect(draw_r, radius, 1.0, Rgba::from_hex(0xFFFFFF, 0.36 * ht));
    }
    if let Some(kind) = icon {
        let icon_sz = (draw_r.h * 0.52).clamp(10.0, 14.0);
        let icon_box = RectF::new(
            draw_r.x + 8.0,
            draw_r.center_y() - icon_sz * 0.5,
            icon_sz,
            icon_sz,
        );
        draw_icon(c, kind, icon_box, fg);
        let text_r = RectF::new(
            icon_box.right() + 4.0,
            draw_r.y,
            (draw_r.right() - icon_box.right() - 10.0).max(8.0),
            draw_r.h,
        );
        c.draw_text(label, text_r, 11.0, TextWeight::SemiBold, TextAlign::Left, fg);
    } else {
        c.draw_text(
            label,
            draw_r.inset(2.0),
            11.0,
            TextWeight::SemiBold,
            TextAlign::Center,
            fg,
        );
    }
    hits.push(rect, action);
}

/// Menggambar tombol ikon bundar halus (gaya header kanan Aya) dengan micro-lift & halo saat kursor menyentuh.
#[allow(clippy::too_many_arguments)]
pub fn draw_icon_button(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    icon: IconKind,
    active: bool,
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
        let gr = inflate_rect(rect, 2.2 * ht);
        c.fill_rounded_rect(
            gr,
            gr.h * 0.5,
            if active {
                p.accent_blue.with_alpha(0.24 * ht)
            } else {
                Rgba::from_hex(0xFFFFFF, 0.10 * ht)
            },
        );
        inflate_rect(rect, 1.0 * ht)
    } else {
        rect
    };
    let bg = if active {
        p.accent_blue.with_alpha(0.28 + 0.14 * ht)
    } else if is_hov {
        p.card_hover_bg
    } else {
        p.card_bg.with_alpha(0.85)
    };
    let fg = if active {
        p.accent_blue
    } else if is_hov {
        p.text_primary
    } else {
        p.text_secondary
    };
    c.fill_rounded_rect(draw_r, draw_r.h * 0.5, bg);
    if is_hov {
        c.fill_rounded_rect(draw_r, draw_r.h * 0.5, Rgba::from_hex(0xFFFFFF, 0.12 * ht));
        c.stroke_rounded_rect(
            draw_r,
            draw_r.h * 0.5,
            1.0,
            if active {
                p.accent_blue.with_alpha(0.65 * ht)
            } else {
                Rgba::from_hex(0xFFFFFF, 0.34 * ht)
            },
        );
    }
    let pad = (draw_r.w.min(draw_r.h) * 0.24).clamp(3.5, 6.0);
    draw_icon(c, icon, draw_r.inset(pad), fg);
    hits.push(rect, action);
}

/// Menggambar satu ikon navigasi bawah ala Aya Notch dengan efek hover halo, micro-lift, dan rim berkilau.
#[allow(clippy::too_many_arguments)]
pub fn draw_nav_icon_item(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    icon: IconKind,
    active: bool,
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
        let gr = inflate_rect(rect, 2.2 * ht);
        c.fill_rounded_rect(
            gr,
            gr.h * 0.5,
            if active {
                p.accent_blue.with_alpha(0.22 * ht)
            } else {
                Rgba::from_hex(0xFFFFFF, 0.09 * ht)
            },
        );
        inflate_rect(rect, 1.15 * ht)
    } else {
        rect
    };
    if active {
        c.fill_rounded_rect(draw_r, draw_r.h * 0.5, p.accent_blue.with_alpha(0.26 + 0.10 * ht));
    } else if is_hov {
        c.fill_rounded_rect(draw_r, draw_r.h * 0.5, p.card_hover_bg.with_alpha(0.92));
    }
    if is_hov {
        c.stroke_rounded_rect(
            draw_r,
            draw_r.h * 0.5,
            0.95,
            if active {
                p.accent_blue.with_alpha(0.65 * ht)
            } else {
                Rgba::from_hex(0xFFFFFF, 0.32 * ht)
            },
        );
    }
    let fg = if active {
        p.accent_blue
    } else if is_hov {
        p.text_primary
    } else {
        p.text_secondary.with_alpha(0.82)
    };
    let icon_sz = (draw_r.w.min(draw_r.h) * (0.58 + 0.06 * ht)).clamp(10.0, 15.0);
    let icon_r = RectF::new(
        draw_r.center_x() - icon_sz * 0.5,
        draw_r.center_y() - icon_sz * 0.5,
        icon_sz,
        icon_sz,
    );
    draw_icon(c, icon, icon_r, fg);
    hits.push(rect, action);
}

/// Menggambar saklar geser iOS/Aya (biru saat ON, abu gelap saat OFF, kenop putih + halo hover saat disentuh).
pub fn draw_ios_toggle(
    c: &Canvas<'_>,
    hits: &mut HitMap,
    rect: RectF,
    on: bool,
    action: UiAction,
    p: &ThemePalette,
) {
    let ht = hits.hover_factor(action);
    let radius = rect.h * 0.5;
    if ht > 0.01 {
        let gr = inflate_rect(rect, 2.0 * ht);
        let halo = if on {
            p.accent_blue.with_alpha(0.32 * ht)
        } else {
            Rgba::from_hex(0xFFFFFF, 0.14 * ht)
        };
        c.fill_rounded_rect(gr, gr.h * 0.5, halo);
    }
    let track_color = if on {
        p.accent_blue
    } else {
        p.card_hover_bg
    };
    c.fill_rounded_rect(rect, radius, track_color);
    if ht > 0.01 {
        c.stroke_rounded_rect(rect, radius, 1.0, Rgba::from_hex(0xFFFFFF, 0.42 * ht));
    }
    let knob_r = (rect.h * 0.5 - 2.2 + 0.55 * ht).max(4.0);
    let knob_x = if on {
        rect.right() - radius
    } else {
        rect.x + radius
    };
    c.fill_circle(knob_x, rect.center_y(), knob_r, Rgba::from_hex(0xFFFFFF, 1.0));
    hits.push(rect, action);
}

/// Menggambar bar progres horizontal tipis tajam.
pub fn draw_progress_bar(c: &Canvas<'_>, rect: RectF, fraction: f32, track: Rgba, fill: Rgba) {
    let r = rect.h * 0.5;
    c.fill_rounded_rect(rect, r, track);
    let fw = (rect.w * fraction.clamp(0.0, 1.0)).max(rect.h);
    if fraction > 0.01 {
        c.fill_rounded_rect(RectF::new(rect.x, rect.y, fw.min(rect.w), rect.h), r, fill);
    }
}

/// Menggambar 5-bar equalizer musik hidup (ciri khas Live Wings & Media Cockpit).
pub fn draw_equalizer_bars(c: &Canvas<'_>, rect: RectF, level: f32, color: Rgba) {
    let weights = [0.44_f32, 0.86, 1.0, 0.72, 0.52];
    let gap = 2.2;
    let bar_w = ((rect.w - gap * 4.0) / 5.0).clamp(1.8, 2.6);
    let total_w = bar_w * 5.0 + gap * 4.0;
    let start_x = rect.x + (rect.w - total_w).max(0.0) * 0.5;
    let energy = level.clamp(0.45, 1.0);
    for (i, &w) in weights.iter().enumerate() {
        let h = (rect.h * (0.28 + 0.72 * w * energy)).max(3.5);
        let x = start_x + (i as f32) * (bar_w + gap);
        let y = rect.center_y() - h * 0.5;
        c.fill_rounded_rect(RectF::new(x, y, bar_w, h), bar_w * 0.5, color);
    }
}
