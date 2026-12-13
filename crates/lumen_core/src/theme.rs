// [Diubah oleh Gemini - 2026-12-08] Token tema clean-room (Apple OLED, Liquid Glass, Titanium, Light) + validator kontras WCAG

use crate::settings::{SurfaceMaterial, ThemeMode};

/// Warna sRGB RGBA dalam rentang 0.0..=1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn from_hex(hex: u32, alpha: f32) -> Self {
        let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
        let b = (hex & 0xFF) as f32 / 255.0;
        Self { r, g, b, a: alpha }
    }

    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { a: alpha, ..self }
    }

    /// Luminansi relatif WCAG 2.1 (0.0 hitam .. 1.0 putih).
    pub fn relative_luminance(self) -> f32 {
        fn lin(c: f32) -> f32 {
            let c = c.clamp(0.0, 1.0);
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    /// Komposisi alpha warna depan di atas latar solid.
    pub fn composite_over(self, bg: Self) -> Self {
        let a = self.a.clamp(0.0, 1.0);
        Self {
            r: self.r * a + bg.r * (1.0 - a),
            g: self.g * a + bg.g * (1.0 - a),
            b: self.b * a + bg.b * (1.0 - a),
            a: 1.0,
        }
    }
}

/// Rasio kontras WCAG 2.1 (1.0..=21.0).
pub fn contrast_ratio(fg: Rgba, bg: Rgba) -> f32 {
    let fg_solid = fg.composite_over(bg);
    let l1 = fg_solid.relative_luminance();
    let l2 = bg.relative_luminance();
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Palet warna lengkap untuk satu kombinasi (material, tema, opasitas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePalette {
    pub shell_bg: Rgba,
    pub shell_border: Rgba,
    pub shell_highlight: Rgba,
    pub card_bg: Rgba,
    pub card_hover_bg: Rgba,
    pub card_border: Rgba,
    pub pill_active_bg: Rgba,
    pub pill_active_fg: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    /// Aksen hijau segar untuk baterai/kamera/status ring (tanpa AI slop ungu).
    pub accent_green: Rgba,
    /// Aksen biru es bersih untuk tombol/slider/navigasi aktif.
    pub accent_blue: Rgba,
    /// Aksen amber hangat untuk mikrofon/pengingat/drag countdown.
    pub accent_amber: Rgba,
    /// Aksen merah jernih untuk peringatan/guard/rekam.
    pub accent_red: Rgba,
    /// Warna garis bloom saat mode Hide-to-Line aktif.
    pub bloom_line: Rgba,
}

impl ThemePalette {
    pub fn resolve(material: SurfaceMaterial, theme: ThemeMode, opacity_pct: u8) -> Self {
        let alpha = (f32::from(opacity_pct.clamp(60, 100)) / 100.0).clamp(0.60, 1.0);
        match theme {
            ThemeMode::Dark => match material {
                SurfaceMaterial::AppleOled => Self {
                    shell_bg: Rgba::from_hex(0x000000, alpha),
                    shell_border: Rgba::from_hex(0xFFFFFF, 0.07),
                    shell_highlight: Rgba::from_hex(0xFFFFFF, 0.04),
                    card_bg: Rgba::from_hex(0x16171D, 0.97),
                    card_hover_bg: Rgba::from_hex(0x21232C, 0.98),
                    card_border: Rgba::from_hex(0xFFFFFF, 0.05),
                    pill_active_bg: Rgba::from_hex(0xFFFFFF, 1.0),
                    pill_active_fg: Rgba::from_hex(0x000000, 1.0),
                    text_primary: Rgba::from_hex(0xFFFFFF, 1.0),
                    text_secondary: Rgba::from_hex(0xB4BCCB, 1.0),
                    text_muted: Rgba::from_hex(0x8891A2, 1.0),
                    accent_green: Rgba::from_hex(0x30D158, 1.0),
                    accent_blue: Rgba::from_hex(0x2997FF, 1.0),
                    accent_amber: Rgba::from_hex(0xFF9F0A, 1.0),
                    accent_red: Rgba::from_hex(0xFF4569, 1.0),
                    bloom_line: Rgba::from_hex(0xE2ECFA, 0.94),
                },
                SurfaceMaterial::LiquidGlass => Self {
                    shell_bg: Rgba::from_hex(0x101520, (alpha * 0.86).clamp(0.62, 0.92)),
                    shell_border: Rgba::from_hex(0xDCEBFF, 0.24),
                    shell_highlight: Rgba::from_hex(0xE8F3FF, 0.12),
                    card_bg: Rgba::from_hex(0x182030, 0.86),
                    card_hover_bg: Rgba::from_hex(0x212C40, 0.90),
                    card_border: Rgba::from_hex(0xDCEBFF, 0.16),
                    pill_active_bg: Rgba::from_hex(0xEDF4FF, 1.0),
                    pill_active_fg: Rgba::from_hex(0x0D1320, 1.0),
                    text_primary: Rgba::from_hex(0xF5F8FD, 1.0),
                    text_secondary: Rgba::from_hex(0xC2CCE0, 1.0),
                    text_muted: Rgba::from_hex(0x95A4BD, 1.0),
                    accent_green: Rgba::from_hex(0x34E88B, 1.0),
                    accent_blue: Rgba::from_hex(0x5BB0FF, 1.0),
                    accent_amber: Rgba::from_hex(0xFAC14D, 1.0),
                    accent_red: Rgba::from_hex(0xF76876, 1.0),
                    bloom_line: Rgba::from_hex(0xC8E2FF, 0.95),
                },
                SurfaceMaterial::Titanium => Self {
                    shell_bg: Rgba::from_hex(0x17191E, alpha),
                    shell_border: Rgba::from_hex(0xD8DEE9, 0.19),
                    shell_highlight: Rgba::from_hex(0xFFFFFF, 0.08),
                    card_bg: Rgba::from_hex(0x21242C, 0.96),
                    card_hover_bg: Rgba::from_hex(0x2A2E38, 0.98),
                    card_border: Rgba::from_hex(0xD8DEE9, 0.13),
                    pill_active_bg: Rgba::from_hex(0xECEFF4, 1.0),
                    pill_active_fg: Rgba::from_hex(0x14171D, 1.0),
                    text_primary: Rgba::from_hex(0xF4F6FA, 1.0),
                    text_secondary: Rgba::from_hex(0xC0C6D3, 1.0),
                    text_muted: Rgba::from_hex(0x98A1B2, 1.0),
                    accent_green: Rgba::from_hex(0x34D980, 1.0),
                    accent_blue: Rgba::from_hex(0x5BA8FF, 1.0),
                    accent_amber: Rgba::from_hex(0xF2B544, 1.0),
                    accent_red: Rgba::from_hex(0xF26470, 1.0),
                    bloom_line: Rgba::from_hex(0xD8DEE9, 0.90),
                },
            },
            ThemeMode::Light => Self {
                shell_bg: Rgba::from_hex(0xF5F7FA, alpha),
                shell_border: Rgba::from_hex(0x0F172A, 0.14),
                shell_highlight: Rgba::from_hex(0xFFFFFF, 0.80),
                card_bg: Rgba::from_hex(0xFFFFFF, 0.96),
                card_hover_bg: Rgba::from_hex(0xEDF1F7, 0.98),
                card_border: Rgba::from_hex(0x0F172A, 0.10),
                pill_active_bg: Rgba::from_hex(0x111827, 1.0),
                pill_active_fg: Rgba::from_hex(0xF8FAFC, 1.0),
                text_primary: Rgba::from_hex(0x0F172A, 1.0),
                text_secondary: Rgba::from_hex(0x334155, 1.0),
                text_muted: Rgba::from_hex(0x526075, 1.0),
                accent_green: Rgba::from_hex(0x12804A, 1.0),
                accent_blue: Rgba::from_hex(0x0B63CE, 1.0),
                accent_amber: Rgba::from_hex(0xB45309, 1.0),
                accent_red: Rgba::from_hex(0xC81E3A, 1.0),
                bloom_line: Rgba::from_hex(0x1E293B, 0.82),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_meet_wcag_contrast_gates() {
        for &material in &SurfaceMaterial::ALL {
            for &theme in &[ThemeMode::Dark, ThemeMode::Light] {
                let p = ThemePalette::resolve(material, theme, 96);
                let solid_shell = p.shell_bg.with_alpha(1.0);
                let solid_card = p.card_bg.composite_over(solid_shell);

                let primary_on_shell = contrast_ratio(p.text_primary, solid_shell);
                let primary_on_card = contrast_ratio(p.text_primary, solid_card);
                let secondary_on_card = contrast_ratio(p.text_secondary, solid_card);
                let muted_on_card = contrast_ratio(p.text_muted, solid_card);
                let pill_contrast = contrast_ratio(p.pill_active_fg, p.pill_active_bg);

                assert!(
                    primary_on_shell >= 10.0,
                    "Primary on shell too low ({primary_on_shell:.2}) for {material:?}/{theme:?}"
                );
                assert!(
                    primary_on_card >= 7.0,
                    "Primary on card too low ({primary_on_card:.2}) for {material:?}/{theme:?}"
                );
                assert!(
                    secondary_on_card >= 5.5,
                    "Secondary on card too low ({secondary_on_card:.2}) for {material:?}/{theme:?}"
                );
                assert!(
                    muted_on_card >= 4.5,
                    "Muted on card too low ({muted_on_card:.2}) for {material:?}/{theme:?}"
                );
                assert!(
                    pill_contrast >= 10.0,
                    "Active pill contrast too low ({pill_contrast:.2}) for {material:?}/{theme:?}"
                );
            }
        }
    }
}
