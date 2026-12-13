// [Diubah oleh Gemini - 2026-12-11] Katalog ikon vektor tajam Direct2D (+ Mosque, Wave, Eye untuk Idle Companion & Pengingat Salat)

use crate::canvas::Canvas;
use lumen_core::layout::RectF;
use lumen_core::theme::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    BatteryBolt,
    HideToLine,
    ShowPill,
    Pin,
    Expand,
    Search,
    Settings,
    Home,
    Music,
    Vinyl,
    Timer,
    Droplet,
    Calendar,
    Bell,
    Sliders,
    Flame,
    Crescent,
    SunCloud,
    Shield,
    Folder,
    Camera,
    Mic,
    Cpu,
    Grip,
    ChevronLeft,
    ChevronRight,
    Play,
    Pause,
    SkipBack,
    SkipForward,
    Speaker,
    Heart,
    Spark,
    Mosque,
    Wave,
    Eye,
    LumenNotchEyes,
}

/// Menggambar ikon vektor minimalis tajam di pusat `rect`.
pub fn draw_icon(c: &Canvas<'_>, kind: IconKind, rect: RectF, color: Rgba) {
    let cx = rect.center_x();
    let cy = rect.center_y();
    let s = rect.w.min(rect.h) * 0.5;
    let sw = (s * 0.22).clamp(1.2, 2.0);

    match kind {
        IconKind::BatteryBolt => {
            c.draw_line(cx + s * 0.14, cy - s * 0.56, cx - s * 0.22, cy + s * 0.04, sw, color);
            c.draw_line(cx - s * 0.22, cy + s * 0.04, cx + s * 0.18, cy + s * 0.04, sw, color);
            c.draw_line(cx + s * 0.18, cy + s * 0.04, cx - s * 0.14, cy + s * 0.56, sw, color);
        }
        IconKind::HideToLine => {
            c.draw_line(cx - s * 0.70, cy - s * 0.40, cx + s * 0.70, cy - s * 0.40, sw * 1.25, color);
            c.draw_line(cx - s * 0.34, cy + s * 0.36, cx, cy + s * 0.02, sw, color);
            c.draw_line(cx, cy + s * 0.02, cx + s * 0.34, cy + s * 0.36, sw, color);
        }
        IconKind::ShowPill => {
            let pill = RectF::new(cx - s * 0.74, cy - s * 0.36, s * 1.48, s * 0.72);
            c.stroke_rounded_rect(pill, pill.h * 0.5, sw, color);
        }
        IconKind::Pin => {
            c.stroke_circle(cx, cy - s * 0.28, s * 0.32, sw, color);
            c.draw_line(cx, cy + s * 0.04, cx, cy + s * 0.64, sw, color);
        }
        IconKind::Expand => {
            // Panah diagonal ⤢ (mode Nook lebar)
            c.draw_line(cx - s * 0.55, cy + s * 0.55, cx + s * 0.55, cy - s * 0.55, sw, color);
            c.draw_line(cx + s * 0.10, cy - s * 0.55, cx + s * 0.55, cy - s * 0.55, sw, color);
            c.draw_line(cx + s * 0.55, cy - s * 0.55, cx + s * 0.55, cy - s * 0.10, sw, color);
            c.draw_line(cx - s * 0.55, cy + s * 0.10, cx - s * 0.55, cy + s * 0.55, sw, color);
            c.draw_line(cx - s * 0.55, cy + s * 0.55, cx - s * 0.10, cy + s * 0.55, sw, color);
        }
        IconKind::Search => {
            c.stroke_circle(cx - s * 0.15, cy - s * 0.15, s * 0.42, sw, color);
            c.draw_line(cx + s * 0.18, cy + s * 0.18, cx + s * 0.58, cy + s * 0.58, sw, color);
        }
        IconKind::Settings => {
            c.stroke_circle(cx, cy, s * 0.56, sw, color);
            c.fill_circle(cx, cy, s * 0.22, color);
        }
        IconKind::Home => {
            // Siluet rumah minimalis
            c.draw_line(cx - s * 0.68, cy - s * 0.04, cx, cy - s * 0.64, sw, color);
            c.draw_line(cx, cy - s * 0.64, cx + s * 0.68, cy - s * 0.04, sw, color);
            c.draw_line(cx - s * 0.48, cy - s * 0.10, cx - s * 0.48, cy + s * 0.58, sw, color);
            c.draw_line(cx + s * 0.48, cy - s * 0.10, cx + s * 0.48, cy + s * 0.58, sw, color);
            c.draw_line(cx - s * 0.48, cy + s * 0.58, cx + s * 0.48, cy + s * 0.58, sw, color);
        }
        IconKind::Music => {
            c.fill_circle(cx - s * 0.34, cy + s * 0.40, s * 0.26, color);
            c.fill_circle(cx + s * 0.34, cy + s * 0.26, s * 0.26, color);
            c.draw_line(cx - s * 0.12, cy + s * 0.36, cx - s * 0.12, cy - s * 0.52, sw * 1.1, color);
            c.draw_line(cx + s * 0.56, cy + s * 0.22, cx + s * 0.56, cy - s * 0.64, sw * 1.1, color);
            c.draw_line(cx - s * 0.12, cy - s * 0.52, cx + s * 0.56, cy - s * 0.64, sw * 1.4, color);
        }
        IconKind::Vinyl => {
            c.fill_circle(cx, cy, s * 0.88, Rgba::from_hex(0x161922, 1.0));
            c.stroke_circle(cx, cy, s * 0.84, 1.2, color.with_alpha(0.35));
            c.stroke_circle(cx, cy, s * 0.58, 0.9, color.with_alpha(0.22));
            c.fill_circle(cx, cy, s * 0.28, color);
            c.fill_circle(cx, cy, s * 0.10, Rgba::from_hex(0x000000, 1.0));
        }
        IconKind::Timer => {
            c.stroke_circle(cx, cy + s * 0.10, s * 0.58, sw, color);
            c.draw_line(cx - s * 0.24, cy - s * 0.64, cx + s * 0.24, cy - s * 0.64, sw, color);
            c.draw_line(cx, cy + s * 0.10, cx, cy - s * 0.24, sw, color);
            c.draw_line(cx, cy + s * 0.10, cx + s * 0.28, cy + s * 0.22, sw, color);
        }
        IconKind::Droplet => {
            // Tetesan air bersih
            c.fill_circle(cx, cy + s * 0.20, s * 0.44, color);
            c.draw_line(cx, cy - s * 0.62, cx - s * 0.36, cy + s * 0.08, sw * 1.3, color);
            c.draw_line(cx, cy - s * 0.62, cx + s * 0.36, cy + s * 0.08, sw * 1.3, color);
        }
        IconKind::Calendar => {
            let box_r = RectF::new(cx - s * 0.60, cy - s * 0.46, s * 1.20, s * 1.04);
            c.stroke_rounded_rect(box_r, s * 0.22, sw, color);
            c.draw_line(box_r.x + 1.0, cy - s * 0.12, box_r.right() - 1.0, cy - s * 0.12, sw * 0.9, color);
            c.draw_line(cx - s * 0.28, cy - s * 0.64, cx - s * 0.28, cy - s * 0.34, sw, color);
            c.draw_line(cx + s * 0.28, cy - s * 0.64, cx + s * 0.28, cy - s * 0.34, sw, color);
        }
        IconKind::Bell => {
            // Lonceng bersih: kubah atas, badan melebar, bibir bawah, dan clapper
            let dome = RectF::new(cx - s * 0.44, cy - s * 0.56, s * 0.88, s * 0.86);
            c.fill_rounded_rect(dome, s * 0.40, color);
            c.fill_rounded_rect(
                RectF::new(cx - s * 0.60, cy + s * 0.14, s * 1.20, s * 0.24),
                s * 0.12,
                color,
            );
            c.fill_circle(cx, cy + s * 0.54, (s * 0.16).max(1.3), color);
        }
        IconKind::Sliders => {
            c.draw_line(cx - s * 0.64, cy - s * 0.34, cx + s * 0.64, cy - s * 0.34, sw * 0.9, color);
            c.fill_circle(cx - s * 0.18, cy - s * 0.34, (s * 0.20).max(1.6), color);
            c.draw_line(cx - s * 0.64, cy + s * 0.34, cx + s * 0.64, cy + s * 0.34, sw * 0.9, color);
            c.fill_circle(cx + s * 0.22, cy + s * 0.34, (s * 0.20).max(1.6), color);
        }
        IconKind::Flame => {
            c.fill_circle(cx, cy + s * 0.16, s * 0.48, color);
            c.fill_circle(cx, cy - s * 0.24, s * 0.25, color);
            c.fill_circle(cx, cy + s * 0.22, s * 0.20, Rgba::from_hex(0xFFF3C4, 0.90));
        }
        IconKind::Crescent => {
            c.draw_crescent(cx, cy, s * 0.62, color);
        }
        IconKind::SunCloud => {
            c.fill_circle(cx - s * 0.22, cy - s * 0.24, s * 0.34, Rgba::from_hex(0xFF9F0A, 1.0));
            let cloud = RectF::new(cx - s * 0.55, cy - s * 0.05, s * 1.2, s * 0.58);
            c.fill_rounded_rect(cloud, cloud.h * 0.5, color);
        }
        IconKind::Shield => {
            let box_r = RectF::new(cx - s * 0.52, cy - s * 0.58, s * 1.04, s * 1.12);
            c.stroke_rounded_rect(box_r, s * 0.34, sw, color);
            c.draw_line(cx - s * 0.22, cy + s * 0.02, cx - s * 0.04, cy + s * 0.22, sw, color);
            c.draw_line(cx - s * 0.04, cy + s * 0.22, cx + s * 0.28, cy - s * 0.18, sw, color);
        }
        IconKind::Folder => {
            let body = RectF::new(cx - s * 0.64, cy - s * 0.34, s * 1.28, s * 0.90);
            c.stroke_rounded_rect(body, s * 0.2, sw, color);
            c.draw_line(cx - s * 0.60, cy - s * 0.52, cx - s * 0.08, cy - s * 0.52, sw, color);
        }
        IconKind::Camera => {
            let body = RectF::new(cx - s * 0.64, cy - s * 0.42, s * 1.28, s * 0.88);
            c.stroke_rounded_rect(body, s * 0.22, sw, color);
            c.stroke_circle(cx, cy + s * 0.02, s * 0.26, sw, color);
        }
        IconKind::Mic => {
            let cap = RectF::new(cx - s * 0.26, cy - s * 0.62, s * 0.52, s * 0.82);
            c.stroke_rounded_rect(cap, cap.w * 0.5, sw, color);
            c.draw_line(cx, cy + s * 0.28, cx, cy + s * 0.64, sw, color);
            c.draw_line(cx - s * 0.32, cy + s * 0.64, cx + s * 0.32, cy + s * 0.64, sw, color);
        }
        IconKind::Cpu => {
            let chip = RectF::new(cx - s * 0.48, cy - s * 0.48, s * 0.96, s * 0.96);
            c.stroke_rounded_rect(chip, s * 0.2, sw, color);
            c.fill_rounded_rect(chip.inset(s * 0.26), s * 0.1, color);
        }
        IconKind::Grip => {
            for &dx in &[-s * 0.26, s * 0.26] {
                for &dy in &[-s * 0.42, 0.0, s * 0.42] {
                    c.fill_circle(cx + dx, cy + dy, (s * 0.13).max(1.1), color);
                }
            }
        }
        IconKind::ChevronLeft => {
            c.draw_line(cx + s * 0.24, cy - s * 0.46, cx - s * 0.24, cy, sw, color);
            c.draw_line(cx - s * 0.24, cy, cx + s * 0.24, cy + s * 0.46, sw, color);
        }
        IconKind::ChevronRight => {
            c.draw_line(cx - s * 0.24, cy - s * 0.46, cx + s * 0.24, cy, sw, color);
            c.draw_line(cx + s * 0.24, cy, cx - s * 0.24, cy + s * 0.46, sw, color);
        }
        IconKind::Play => {
            c.draw_line(cx - s * 0.32, cy - s * 0.54, cx + s * 0.48, cy, sw * 1.4, color);
            c.draw_line(cx + s * 0.48, cy, cx - s * 0.32, cy + s * 0.54, sw * 1.4, color);
            c.draw_line(cx - s * 0.32, cy - s * 0.54, cx - s * 0.32, cy + s * 0.54, sw * 1.4, color);
        }
        IconKind::Pause => {
            let bw = (s * 0.26).max(2.2);
            let bh = s * 1.05;
            c.fill_rounded_rect(RectF::new(cx - s * 0.38, cy - bh * 0.5, bw, bh), bw * 0.4, color);
            c.fill_rounded_rect(RectF::new(cx + s * 0.12, cy - bh * 0.5, bw, bh), bw * 0.4, color);
        }
        IconKind::SkipBack => {
            c.draw_line(cx - s * 0.48, cy - s * 0.44, cx - s * 0.48, cy + s * 0.44, sw * 1.15, color);
            c.draw_line(cx + s * 0.44, cy - s * 0.44, cx - s * 0.16, cy, sw * 1.15, color);
            c.draw_line(cx - s * 0.16, cy, cx + s * 0.44, cy + s * 0.44, sw * 1.15, color);
        }
        IconKind::SkipForward => {
            c.draw_line(cx + s * 0.48, cy - s * 0.44, cx + s * 0.48, cy + s * 0.44, sw * 1.15, color);
            c.draw_line(cx - s * 0.44, cy - s * 0.44, cx + s * 0.16, cy, sw * 1.15, color);
            c.draw_line(cx + s * 0.16, cy, cx - s * 0.44, cy + s * 0.44, sw * 1.15, color);
        }
        IconKind::Speaker => {
            c.fill_rounded_rect(RectF::new(cx - s * 0.56, cy - s * 0.24, s * 0.42, s * 0.48), 1.5, color);
            c.draw_line(cx - s * 0.14, cy - s * 0.24, cx + s * 0.24, cy - s * 0.52, sw, color);
            c.draw_line(cx - s * 0.14, cy + s * 0.24, cx + s * 0.24, cy + s * 0.52, sw, color);
            c.draw_line(cx + s * 0.24, cy - s * 0.52, cx + s * 0.24, cy + s * 0.52, sw, color);
            c.draw_line(cx + s * 0.50, cy - s * 0.24, cx + s * 0.50, cy + s * 0.24, sw, color);
        }
        IconKind::Heart => {
            c.fill_circle(cx - s * 0.28, cy - s * 0.16, s * 0.34, color);
            c.fill_circle(cx + s * 0.28, cy - s * 0.16, s * 0.34, color);
            c.draw_line(cx - s * 0.54, cy + s * 0.02, cx, cy + s * 0.58, sw * 1.8, color);
            c.draw_line(cx + s * 0.54, cy + s * 0.02, cx, cy + s * 0.58, sw * 1.8, color);
            c.fill_circle(cx, cy + s * 0.12, s * 0.34, color);
        }
        IconKind::Spark => {
            // Bintang 4-arah kecil / kaca pembesar aksi cepat (bebas terlihat seperti tombol '+')
            c.draw_line(cx, cy - s * 0.64, cx + s * 0.20, cy - s * 0.20, sw * 0.95, color);
            c.draw_line(cx + s * 0.20, cy - s * 0.20, cx + s * 0.64, cy, sw * 0.95, color);
            c.draw_line(cx + s * 0.64, cy, cx + s * 0.20, cy + s * 0.20, sw * 0.95, color);
            c.draw_line(cx + s * 0.20, cy + s * 0.20, cx, cy + s * 0.64, sw * 0.95, color);
            c.draw_line(cx, cy + s * 0.64, cx - s * 0.20, cy + s * 0.20, sw * 0.95, color);
            c.draw_line(cx - s * 0.20, cy + s * 0.20, cx - s * 0.64, cy, sw * 0.95, color);
            c.draw_line(cx - s * 0.64, cy, cx - s * 0.20, cy - s * 0.20, sw * 0.95, color);
            c.draw_line(cx - s * 0.20, cy - s * 0.20, cx, cy - s * 0.64, sw * 0.95, color);
            c.fill_circle(cx, cy, s * 0.16, color);
        }
        IconKind::Mosque => {
            // Siluet kubah masjid + bulan sabit puncak + dua menara tipis samping + pintu lengkung
            c.fill_circle(cx, cy - s * 0.04, s * 0.44, color);
            c.fill_rounded_rect(
                RectF::new(cx - s * 0.56, cy + s * 0.02, s * 1.12, s * 0.58),
                s * 0.12,
                color,
            );
            // Menara kiri & kanan tipis
            c.fill_rounded_rect(
                RectF::new(cx - s * 0.72, cy - s * 0.28, s * 0.16, s * 0.88),
                s * 0.07,
                color.with_alpha(0.88),
            );
            c.fill_rounded_rect(
                RectF::new(cx + s * 0.56, cy - s * 0.28, s * 0.16, s * 0.88),
                s * 0.07,
                color.with_alpha(0.88),
            );
            // Bulan sabit mikro di puncak kubah
            c.draw_crescent(cx, cy - s * 0.66, (s * 0.22).max(2.0), color);
            // Pintu gelap kontras di tengah dasar
            c.fill_rounded_rect(
                RectF::new(cx - s * 0.16, cy + s * 0.22, s * 0.32, s * 0.38),
                s * 0.14,
                Rgba::from_hex(0x06080C, 0.88),
            );
        }
        IconKind::Wave => {
            // Gelembung obrolan ramah + senyum mikro untuk sapaan "Hi!"
            let bubble = RectF::new(cx - s * 0.66, cy - s * 0.52, s * 1.32, s * 0.94);
            c.stroke_rounded_rect(bubble, s * 0.42, sw, color);
            c.draw_line(cx - s * 0.26, cy + s * 0.40, cx - s * 0.48, cy + s * 0.66, sw, color);
            c.fill_circle(cx - s * 0.24, cy - s * 0.10, (s * 0.12).max(1.2), color);
            c.fill_circle(cx + s * 0.24, cy - s * 0.10, (s * 0.12).max(1.2), color);
            c.draw_line(cx - s * 0.18, cy + s * 0.14, cx, cy + s * 0.22, sw * 0.85, color);
            c.draw_line(cx, cy + s * 0.22, cx + s * 0.18, cy + s * 0.14, sw * 0.85, color);
        }
        IconKind::Eye => {
            // Kontur mata relaks 20-20-20
            let outer = RectF::new(cx - s * 0.72, cy - s * 0.38, s * 1.44, s * 0.76);
            c.stroke_rounded_rect(outer, s * 0.38, sw, color);
            c.fill_circle(cx, cy, (s * 0.24).max(1.8), color);
            c.fill_circle(cx - s * 0.08, cy - s * 0.08, (s * 0.08).max(0.8), Rgba::from_hex(0xFFFFFF, 0.9));
        }
        IconKind::LumenNotchEyes => {
            // Ikon khas Lumen Notch: squircle hitam pekat OLED + sepasang mata idle hijau #30D158
            let box_sz = s * 1.88;
            let outer = RectF::new(cx - box_sz * 0.5, cy - box_sz * 0.5, box_sz, box_sz);
            let rad = (box_sz * 0.24).max(2.0);
            c.fill_rounded_rect(outer, rad, Rgba::from_hex(0x000000, 1.0));
            c.stroke_rounded_rect(outer, rad, (s * 0.09).clamp(0.8, 1.4), Rgba::from_hex(0xFFFFFF, 0.16));
            let ew = (box_sz * 0.17).max(1.8);
            let eh = (box_sz * 0.35).max(3.6);
            let er = ew * 0.5;
            let gap = box_sz * 0.31;
            let eye_col = Rgba::from_hex(0x30D158, 1.0);
            for ex in [cx - gap * 0.5, cx + gap * 0.5] {
                c.fill_rounded_rect(
                    RectF::new(ex - ew * 0.5, cy - eh * 0.5, ew, eh),
                    er,
                    eye_col,
                );
                if box_sz >= 18.0 {
                    c.fill_circle(
                        ex - ew * 0.16,
                        cy - eh * 0.24,
                        (ew * 0.18).max(0.6),
                        Rgba::from_hex(0xFFFFFF, 0.88),
                    );
                }
            }
        }
    }
}
