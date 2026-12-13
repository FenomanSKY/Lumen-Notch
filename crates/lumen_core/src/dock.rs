// [Diubah oleh Gemini - 2026-12-10] Model Windows Pro Suite: Bottom Dock macOS (Material, Stacks, Preview, Profil Browser), Multi-Widget 10 Jenis, Display Projection, & Wallpaper Studio

use crate::layout::RectF;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Bitmap premultiplied-BGRA ringan untuk sampul album GSMTC & ikon aplikasi Windows (Direct2D).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgraBitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl BgraBitmap {
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.pixels.len() == (self.width as usize) * (self.height as usize) * 4
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockAppItem {
    pub id: String,
    pub name: String,
    pub target: String,
    pub hwnd: usize,
    pub running: bool,
    pub pinned: bool,
    pub accent_hex: u32,
    #[serde(skip)]
    pub icon: Option<Arc<BgraBitmap>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DockMaterial {
    #[default]
    LiquidGlass,
    AppleOled,
    Flat,
}

impl DockMaterial {
    pub fn label_id(self) -> &'static str {
        match self {
            Self::LiquidGlass => "Liquid Glass",
            Self::AppleOled => "Apple OLED",
            Self::Flat => "Datar Minimal",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::LiquidGlass => Self::AppleOled,
            Self::AppleOled => Self::Flat,
            Self::Flat => Self::LiquidGlass,
        }
    }
}

/// Jenis popup tumpukan Dock (Downloads atau Recycle Bin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockStackKind {
    Downloads,
    RecycleBin,
}

/// Satu berkas terbaru di folder Downloads untuk popup Stack Dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadStackEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
}

/// Statistik Recycle Bin Windows asli (`SHQueryRecycleBinW`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecycleBinStats {
    pub item_count: u64,
    pub total_bytes: u64,
}

/// Lencana profil browser lokal (hanya membaca `profile.info_cache`, 0 kredensial/cookie).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserProfileBadge {
    pub browser: String,
    pub profile_name: String,
}

/// Mode proyeksi layar Windows (`DisplaySwitch.exe`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayProjectionMode {
    Internal,
    Clone,
    #[default]
    Extend,
    External,
}

impl DisplayProjectionMode {
    pub const ALL: [Self; 4] = [Self::Internal, Self::Clone, Self::Extend, Self::External];

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Internal => "PC Saja",
            Self::Clone => "Duplikat",
            Self::Extend => "Perluas",
            Self::External => "Layar 2",
        }
    }

    pub fn displayswitch_arg(self) -> &'static str {
        match self {
            Self::Internal => "/internal",
            Self::Clone => "/clone",
            Self::Extend => "/extend",
            Self::External => "/external",
        }
    }
}

/// 10 jenis widget desktop independen ala Aya Pro Widgets (dapat tampil beberapa sekaligus).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DesktopWidgetKind {
    #[default]
    Clock,
    Prayer,
    Music,
    Water,
    Tasks,
    StreakGuard,
    System,
    Calendar,
    Notes,
    PhotoGallery,
}

impl DesktopWidgetKind {
    pub const ALL: [Self; 10] = [
        Self::Clock,
        Self::Prayer,
        Self::Music,
        Self::Water,
        Self::Tasks,
        Self::StreakGuard,
        Self::System,
        Self::Calendar,
        Self::Notes,
        Self::PhotoGallery,
    ];

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Clock => "Jam & Cuaca",
            Self::Prayer => "Jadwal Salat",
            Self::Music => "Pemutar Musik",
            Self::Water => "Target Air",
            Self::Tasks => "Daftar Tugas",
            Self::StreakGuard => "Streak & Guard",
            Self::System => "Sistem & AI",
            Self::Calendar => "Agenda & Libur",
            Self::Notes => "Catatan Cepat",
            Self::PhotoGallery => "Galeri Foto",
        }
    }
}

/// Ukuran preset kartu Desktop Widget (Kecil / Sedang / Besar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl WidgetSize {
    pub fn dims_dip(self) -> (f32, f32) {
        match self {
            Self::Small => (188.0, 112.0),
            Self::Medium => (260.0, 138.0),
            Self::Large => (320.0, 174.0),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Small => Self::Medium,
            Self::Medium => Self::Large,
            Self::Large => Self::Small,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Small => "S",
            Self::Medium => "M",
            Self::Large => "L",
        }
    }
}

/// Satu instansi widget melayang di desktop (bisa banyak sekaligus, tiap kartu draggable + snap 16 DIP).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopWidgetInstance {
    pub id: u32,
    pub kind: DesktopWidgetKind,
    pub x_dip: f32,
    pub y_dip: f32,
    pub size: WidgetSize,
    pub always_on_top: bool,
}

impl Default for DesktopWidgetInstance {
    fn default() -> Self {
        Self {
            id: 1,
            kind: DesktopWidgetKind::Clock,
            x_dip: 1088.0,
            y_dip: 48.0,
            size: WidgetSize::Medium,
            always_on_top: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DockLayoutItem {
    pub index: usize,
    pub rect: RectF,
    pub scale: f32,
}

#[derive(Debug, Clone)]
pub struct DockLayout {
    pub shell: RectF,
    pub items: Vec<DockLayoutItem>,
    pub divider_x: f32,
    pub downloads_rect: RectF,
    pub trash_rect: RectF,
}

/// Menghitung tata letak Bottom Dock macOS dengan efek magnification Gaussian mulus + tumpukan Downloads & Recycle Bin.
pub fn solve_dock_layout(
    canvas_w: f32,
    canvas_h: f32,
    item_count: usize,
    hover_x_dip: Option<f32>,
    magnify: bool,
) -> DockLayout {
    let count = item_count.max(1);
    let base_sz = 44.0_f32;
    let gap = 8.0_f32;
    let pad_x = 14.0_f32;
    let stack_extra = 12.0 + base_sz * 2.0 + gap; // pemisah + tumpukan Downloads & Recycle Bin
    let shell_h = 58.0_f32;
    let shell_y = (canvas_h - shell_h - 6.0).max(0.0);

    // Hitung skala tiap ikon berdasarkan jarak horizontal kursor
    let raw_apps_w = (count as f32) * base_sz + (count.saturating_sub(1) as f32) * gap;
    let raw_total = raw_apps_w + stack_extra;
    let start_x = (canvas_w - raw_total) * 0.5;
    let mut scales = Vec::with_capacity(count);
    for i in 0..count {
        let cx = start_x + (i as f32) * (base_sz + gap) + base_sz * 0.5;
        let sc = if magnify {
            if let Some(hx) = hover_x_dip {
                let dist = (hx - cx).abs();
                let sigma = 72.0_f32;
                let boost = (-((dist * dist) / (2.0 * sigma * sigma))).exp() * 0.36;
                1.0 + boost
            } else {
                1.0
            }
        } else {
            1.0
        };
        scales.push(sc);
    }

    let apps_w: f32 = scales.iter().map(|&s| base_sz * s).sum::<f32>()
        + (count.saturating_sub(1) as f32) * gap;
    let total_w = apps_w + stack_extra;
    let shell_w = (total_w + pad_x * 2.0).min(canvas_w - 12.0).max(160.0);
    let shell_x = (canvas_w - shell_w) * 0.5;
    let shell = RectF::new(shell_x, shell_y, shell_w, shell_h);

    let mut items = Vec::with_capacity(count);
    let mut x = shell.center_x() - total_w * 0.5;
    for (index, &scale) in scales.iter().enumerate() {
        let sz = base_sz * scale;
        let y = shell.bottom() - 8.0 - sz;
        items.push(DockLayoutItem {
            index,
            rect: RectF::new(x, y, sz, sz),
            scale,
        });
        x += sz + gap;
    }

    let divider_x = x + 2.0;
    let stack_y = shell.bottom() - 8.0 - base_sz;
    let downloads_rect = RectF::new(divider_x + 8.0, stack_y, base_sz, base_sz);
    let trash_rect = RectF::new(downloads_rect.right() + gap, stack_y, base_sz, base_sz);

    DockLayout {
        shell,
        items,
        divider_x,
        downloads_rect,
        trash_rect,
    }
}

/// Jenis wallpaper prosedural Fase 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WallpaperKind {
    #[default]
    AuroraObsidian,
    EmeraldMist,
    WarmDusk,
    GeometricGrid,
}

impl WallpaperKind {
    pub const ALL: [WallpaperKind; 4] = [
        WallpaperKind::AuroraObsidian,
        WallpaperKind::EmeraldMist,
        WallpaperKind::WarmDusk,
        WallpaperKind::GeometricGrid,
    ];

    pub fn label_id(self) -> &'static str {
        match self {
            WallpaperKind::AuroraObsidian => "Aurora Gelap",
            WallpaperKind::EmeraldMist => "Kabut Zamrud",
            WallpaperKind::WarmDusk => "Senja Hangat",
            WallpaperKind::GeometricGrid => "Pola Geometris",
        }
    }

    pub fn next(self) -> Self {
        match self {
            WallpaperKind::AuroraObsidian => WallpaperKind::EmeraldMist,
            WallpaperKind::EmeraldMist => WallpaperKind::WarmDusk,
            WallpaperKind::WarmDusk => WallpaperKind::GeometricGrid,
            WallpaperKind::GeometricGrid => WallpaperKind::AuroraObsidian,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_magnification_enlarges_hovered_icon_without_overlap() {
        let layout = solve_dock_layout(900.0, 96.0, 6, Some(450.0), true);
        assert_eq!(layout.items.len(), 6);
        assert!(layout.items[2].scale > 1.2 || layout.items[3].scale > 1.2);
        for w in layout.items.windows(2) {
            assert!(w[0].rect.right() < w[1].rect.x + 0.01);
        }
    }
}
