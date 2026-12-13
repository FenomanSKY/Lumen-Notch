// [Diubah oleh Gemini - 2026-12-12] Fasade gambar Direct2D 1 + DirectWrite (+ Garis Bloom GPU identik Glass Island: radial halo + 7-stop filament + equalizer beat bar)

use crate::device::{BitmapCacheKey, GraphicsDevice, TextFormatKey};
use lumen_core::dock::BgraBitmap;
use lumen_core::layout::RectF;
use lumen_core::theme::Rgba;
use std::f32::consts::PI;
use windows::core::{HSTRING, Result};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Brush, ID2D1Factory, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::Vector2;

#[inline]
fn pt(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_REGULAR,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextWeight {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub struct Canvas<'a> {
    pub dev: &'a GraphicsDevice,
    pub rtl: bool,
}

impl<'a> Canvas<'a> {
    pub fn new(dev: &'a GraphicsDevice, rtl: bool) -> Self {
        unsafe {
            dev.d2d_context
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dev.d2d_context
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Self { dev, rtl }
    }

    pub fn clear_transparent(&self) {
        unsafe {
            self.dev.d2d_context.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    pub fn clear_color(&self, color: Rgba) {
        unsafe {
            self.dev.d2d_context.Clear(Some(&to_d2d_color(color)));
        }
    }

    /// Mengembalikan solid brush Direct2D yang dipakai ulang (`SetColor`) — 0 alokasi COM per draw call!
    pub fn brush(&self, color: Rgba) -> Result<ID2D1SolidColorBrush> {
        let d2d_col = to_d2d_color(color);
        let mut slot = self.dev.cached_solid_brush.borrow_mut();
        if let Some(existing) = slot.as_ref() {
            unsafe {
                existing.SetColor(&d2d_col);
            }
            return Ok(existing.clone());
        }
        let created = unsafe { self.dev.d2d_context.CreateSolidColorBrush(&d2d_col, None)? };
        *slot = Some(created.clone());
        Ok(created)
    }

    pub fn fill_rounded_rect(&self, rect: RectF, radius: f32, color: Rgba) {
        if let Ok(b) = self.brush(color) {
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.dev.d2d_context.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    pub fn stroke_rounded_rect(&self, rect: RectF, radius: f32, width: f32, color: Rgba) {
        if let Ok(b) = self.brush(color) {
            let inset = width * 0.5;
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect.inset(inset)),
                radiusX: (radius - inset).max(0.0),
                radiusY: (radius - inset).max(0.0),
            };
            unsafe {
                self.dev
                    .d2d_context
                    .DrawRoundedRectangle(&rr, &b, width, None);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        if let Ok(b) = self.brush(color) {
            let el = D2D1_ELLIPSE {
                point: pt(cx, cy),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.dev.d2d_context.FillEllipse(&el, &b);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, width: f32, color: Rgba) {
        if let Ok(b) = self.brush(color) {
            let el = D2D1_ELLIPSE {
                point: pt(cx, cy),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.dev.d2d_context.DrawEllipse(&el, &b, width, None);
            }
        }
    }

    pub fn draw_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Rgba) {
        if let Ok(b) = self.brush(color) {
            let style = self.round_stroke_style().ok();
            unsafe {
                self.dev.d2d_context.DrawLine(
                    pt(x0, y0),
                    pt(x1, y1),
                    &b,
                    width,
                    style.as_ref(),
                );
            }
        }
    }

    /// Menggambar bitmap premultiplied-BGRA8 (sampul album GSMTC atau ikon Windows asli) dengan potongan sudut membulat.
    pub fn draw_bgra_bitmap(&self, bmp: &BgraBitmap, dest: RectF, corner_radius: f32) -> bool {
        if !bmp.is_valid() || dest.w <= 1.0 || dest.h <= 1.0 {
            return false;
        }
        self.draw_raw_bgra_clipped(bmp.width, bmp.height, &bmp.pixels, dest, corner_radius)
    }

    /// Menggambar piksel BGRA8 mentah (termasuk tangkapan layar penuh untuk Snip & Color Loupe),
    /// dengan cache `ID2D1Bitmap1` VRAM untuk ikon & sampul album berukuran kecil/sedang (<= 512px).
    pub fn draw_raw_bgra_clipped(
        &self,
        width: u32,
        height: u32,
        pixels: &[u8],
        dest: RectF,
        corner_radius: f32,
    ) -> bool {
        let expected = (width as usize) * (height as usize) * 4;
        if width == 0 || height == 0 || pixels.len() < expected {
            return false;
        }
        let cacheable = width <= 512 && height <= 512;
        let cache_key = if cacheable {
            let n = expected;
            let sample_hash = ((pixels[0] as u64) << 48)
                ^ ((pixels[n / 3] as u64) << 32)
                ^ ((pixels[(n * 2) / 3] as u64) << 16)
                ^ (pixels[n - 1] as u64);
            Some(BitmapCacheKey {
                ptr: pixels.as_ptr() as usize,
                len: expected,
                width,
                height,
                sample_hash,
            })
        } else {
            None
        };

        let d2d_bmp = if let Some(key) = cache_key {
            let cached_hit = self.dev.cached_bitmaps.borrow().get(&key).cloned();
            if let Some(hit) = cached_hit {
                hit
            } else {
                let props = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                    colorContext: std::mem::ManuallyDrop::new(None),
                };
                let Ok(created) = (unsafe {
                    self.dev.d2d_context.CreateBitmap(
                        D2D_SIZE_U { width, height },
                        Some(pixels.as_ptr().cast()),
                        width * 4,
                        &props,
                    )
                }) else {
                    return false;
                };
                let mut cache = self.dev.cached_bitmaps.borrow_mut();
                if cache.len() >= 48 {
                    cache.clear();
                }
                cache.insert(key, created.clone());
                created
            }
        } else {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let Ok(created) = (unsafe {
                self.dev.d2d_context.CreateBitmap(
                    D2D_SIZE_U { width, height },
                    Some(pixels.as_ptr().cast()),
                    width * 4,
                    &props,
                )
            }) else {
                return false;
            };
            created
        };
        let dst_rect = to_d2d_rect(dest);
        if corner_radius > 0.5 {
            let rr = D2D1_ROUNDED_RECT {
                rect: dst_rect,
                radiusX: corner_radius,
                radiusY: corner_radius,
            };
            if let Ok(geom) = unsafe { self.dev.d2d_factory.CreateRoundedRectangleGeometry(&rr) } {
                let params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: dst_rect,
                    geometricMask: std::mem::ManuallyDrop::new(Some(geom.into())),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: windows_numerics::Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                unsafe {
                    self.dev.d2d_context.PushLayer(&params, None);
                    self.dev.d2d_context.DrawBitmap(
                        &d2d_bmp,
                        Some(&dst_rect),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                    self.dev.d2d_context.PopLayer();
                    // Lepas referensi COM pada ManuallyDrop
                    let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
                    let _ = std::mem::ManuallyDrop::into_inner(params.opacityBrush);
                }
                return true;
            }
        }
        unsafe {
            self.dev.d2d_context.DrawBitmap(
                &d2d_bmp,
                Some(&dst_rect),
                1.0,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
        true
    }

    /// Menggambar busur cincin status (0.0..=1.0) searah jarum jam dimulai dari jam 12.
    pub fn draw_arc_ring(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        fraction: f32,
        stroke_width: f32,
        color: Rgba,
    ) {
        let f = fraction.clamp(0.0, 1.0);
        if f <= 0.005 {
            return;
        }
        if f >= 0.995 {
            self.stroke_circle(cx, cy, radius, stroke_width, color);
            return;
        }
        let start_angle = -PI * 0.5;
        let sweep = f * 2.0 * PI;
        let end_angle = start_angle + sweep;
        let start = pt(
            cx + radius * start_angle.cos(),
            cy + radius * start_angle.sin(),
        );
        let end = pt(
            cx + radius * end_angle.cos(),
            cy + radius * end_angle.sin(),
        );
        let Ok(geo) = (unsafe { self.dev.d2d_factory.CreatePathGeometry() }) else {
            return;
        };
        let Ok(sink) = (unsafe { geo.Open() }) else {
            return;
        };
        unsafe {
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: end,
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if f > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
        }
        if let Ok(b) = self.brush(color) {
            let style = self.round_stroke_style().ok();
            unsafe {
                self.dev
                    .d2d_context
                    .DrawGeometry(&geo, &b, stroke_width, style.as_ref());
            }
        }
    }

    /// Menggambar bulan sabit vektor murni (2 busur berlawanan, bebas artefak warna latar di Tema Gelap/Terang).
    pub fn draw_crescent(&self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        let r = radius.max(2.0);
        let top = pt(cx + r * 0.25, cy - r * 0.92);
        let bottom = pt(cx + r * 0.25, cy + r * 0.92);
        let Ok(geo) = (unsafe { self.dev.d2d_factory.CreatePathGeometry() }) else {
            return;
        };
        let Ok(sink) = (unsafe { geo.Open() }) else {
            return;
        };
        unsafe {
            sink.BeginFigure(top, D2D1_FIGURE_BEGIN_FILLED);
            // Busur luar sisi kiri (counter-clockwise, besar)
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: bottom,
                size: D2D_SIZE_F {
                    width: r,
                    height: r,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_LARGE,
            });
            // Busur cekung dalam (clockwise, kecil)
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: top,
                size: D2D_SIZE_F {
                    width: r * 0.88,
                    height: r * 0.88,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
        }
        if let Ok(b) = self.brush(color) {
            unsafe {
                self.dev.d2d_context.FillGeometry(&geo, &b, None);
            }
        }
    }

    /// Menggambar busur senyum setengah lingkaran `^` (ujung membulat) untuk ekspresi Center-Stage IdleEyes `"Hai!"`.
    pub fn draw_smile_arc(&self, cx: f32, cy: f32, radius: f32, stroke_width: f32, color: Rgba) {
        let r = radius.max(2.0);
        let Ok(geo) = (unsafe { self.dev.d2d_factory.CreatePathGeometry() }) else {
            return;
        };
        let Ok(sink) = (unsafe { geo.Open() }) else {
            return;
        };
        let start = pt(cx - r, cy + r * 0.25);
        let end = pt(cx + r, cy + r * 0.25);
        unsafe {
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: end,
                size: D2D_SIZE_F {
                    width: r,
                    height: r * 0.92,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
        }
        if let Ok(b) = self.brush(color) {
            let style = self.round_stroke_style().ok();
            unsafe {
                self.dev
                    .d2d_context
                    .DrawGeometry(&geo, &b, stroke_width, style.as_ref());
            }
        }
    }

    /// Menggambar goresan pena cursive `"hello"` progresif (`progress: 0.0..=1.0`) dengan spline Catmull-Rom halus & pendar lembut.
    pub fn draw_cursive_hello(&self, rect: RectF, progress: f32, opacity: f32, color: Rgba) {
        let prog = progress.clamp(0.0, 1.0);
        let op = opacity.clamp(0.0, 1.0);
        if prog <= 0.005 || op <= 0.01 {
            return;
        }
        // Titik kontrol kurva kaligrafi kontinu "h - e - l - l - o" dalam koordinat normalisasi [0..1] x [0..1]
        const CTRL: &[(f32, f32)] = &[
            (0.03, 0.72),
            (0.08, 0.45),
            (0.135, 0.14),
            (0.11, 0.08),
            (0.082, 0.16),
            (0.072, 0.56),
            (0.068, 0.84),
            (0.095, 0.56),
            (0.148, 0.45),
            (0.188, 0.56),
            (0.192, 0.81),
            (0.245, 0.76),
            // e
            (0.285, 0.67),
            (0.345, 0.56),
            (0.34, 0.44),
            (0.295, 0.46),
            (0.278, 0.65),
            (0.316, 0.83),
            (0.39, 0.76),
            // l1
            (0.44, 0.50),
            (0.49, 0.13),
            (0.468, 0.07),
            (0.438, 0.17),
            (0.428, 0.58),
            (0.442, 0.83),
            (0.515, 0.77),
            // l2
            (0.568, 0.50),
            (0.618, 0.13),
            (0.596, 0.07),
            (0.566, 0.17),
            (0.556, 0.58),
            (0.57, 0.83),
            (0.642, 0.77),
            // o (oval tertutup rapi dengan ekor keluar kanan atas khas Apple hello)
            (0.688, 0.62),
            (0.705, 0.48),
            (0.765, 0.44),
            (0.818, 0.52),
            (0.812, 0.72),
            (0.752, 0.83),
            (0.692, 0.74),
            (0.698, 0.54),
            (0.752, 0.44),
            (0.812, 0.49),
            (0.848, 0.55),
            (0.925, 0.48),
        ];

        // Subdivisi Catmull-Rom untuk kurva kaligrafi mulus
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(CTRL.len() * 6);
        let n = CTRL.len();
        for i in 0..n - 1 {
            let p0 = CTRL[i.saturating_sub(1)];
            let p1 = CTRL[i];
            let p2 = CTRL[i + 1];
            let p3 = CTRL[(i + 2).min(n - 1)];
            let steps = 6;
            for s in 0..steps {
                let t = s as f32 / steps as f32;
                let t2 = t * t;
                let t3 = t2 * t;
                let x = 0.5
                    * ((2.0 * p1.0)
                        + (-p0.0 + p2.0) * t
                        + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                        + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
                let y = 0.5
                    * ((2.0 * p1.1)
                        + (-p0.1 + p2.1) * t
                        + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                        + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
                pts.push((rect.x + x * rect.w, rect.y + y * rect.h));
            }
        }
        let last = CTRL[n - 1];
        pts.push((rect.x + last.0 * rect.w, rect.y + last.1 * rect.h));

        // Hitung total panjang busur lalu bangun path sampai panjang `prog * total`
        let mut cum = Vec::with_capacity(pts.len());
        let mut total_len = 0.0_f32;
        cum.push(0.0);
        for w in pts.windows(2) {
            let dx = w[1].0 - w[0].0;
            let dy = w[1].1 - w[0].1;
            total_len += (dx * dx + dy * dy).sqrt();
            cum.push(total_len);
        }
        if total_len <= 1.0 {
            return;
        }
        let target_len = total_len * prog;

        let Ok(geo) = (unsafe { self.dev.d2d_factory.CreatePathGeometry() }) else {
            return;
        };
        let Ok(sink) = (unsafe { geo.Open() }) else {
            return;
        };
        unsafe {
            sink.BeginFigure(pt(pts[0].0, pts[0].1), D2D1_FIGURE_BEGIN_HOLLOW);
            for i in 1..pts.len() {
                if cum[i] <= target_len {
                    sink.AddLine(pt(pts[i].0, pts[i].1));
                } else {
                    let seg_len = (cum[i] - cum[i - 1]).max(1e-4);
                    let frac = ((target_len - cum[i - 1]) / seg_len).clamp(0.0, 1.0);
                    let px = pts[i - 1].0 + (pts[i].0 - pts[i - 1].0) * frac;
                    let py = pts[i - 1].1 + (pts[i].1 - pts[i - 1].1) * frac;
                    sink.AddLine(pt(px, py));
                    break;
                }
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
        }

        let stroke_w = (rect.h * 0.115).clamp(2.4, 4.0);
        let style = self.round_stroke_style().ok();
        // Lapisan glow lembut di belakang pena + goresan putih OLED tajam di depan
        if let Ok(glow_b) = self.brush(color.with_alpha(0.24 * op)) {
            unsafe {
                self.dev
                    .d2d_context
                    .DrawGeometry(&geo, &glow_b, stroke_w * 2.1, style.as_ref());
            }
        }
        if let Ok(main_b) = self.brush(color.with_alpha(0.98 * op)) {
            unsafe {
                self.dev
                    .d2d_context
                    .DrawGeometry(&geo, &main_b, stroke_w, style.as_ref());
            }
        }
    }

    /// Menggambar efek bloom cahaya warna lembut di sekeliling tepi kapsul notifikasi (menyesuaikan warna aplikasi).
    /// Dipanggil SEBELUM dan/atau SESUDAH cangkang hitam OLED: pendar luar halus (5 lapis Gaussian + spill radial bawah)
    /// tanpa tepi kotak kaku, plus garis rim tipis berkilau di sekeliling kapsul.
    pub fn draw_notif_edge_bloom_outer(
        &self,
        rect: RectF,
        radius: f32,
        color: Rgba,
        intensity: f32,
        pulse: f32,
    ) {
        let strength = (intensity * pulse).clamp(0.0, 1.0);
        if strength <= 0.015 {
            return;
        }
        // 1. Pendar luar 4-lapis perimeter halus memudar secara Gaussian
        let rings: [(f32, f32); 4] = [
            (6.2, 0.055),
            (4.1, 0.11),
            (2.3, 0.19),
            (1.0, 0.30),
        ];
        for (pad, a) in rings {
            let outer = RectF::new(
                rect.x - pad,
                (rect.y - pad * 0.65).max(0.0),
                rect.w + pad * 2.0,
                rect.h + pad * 1.65,
            );
            let r = (radius + pad * 0.72).min(outer.h * 0.5);
            self.fill_rounded_rect(outer, r, color.with_alpha((a * strength).clamp(0.0, 0.62)));
        }

        // 2. Spill cahaya radial lembut di bawah tengah kapsul notifikasi
        let spill = RectF::new(
            rect.x - 10.0,
            rect.y,
            rect.w + 20.0,
            rect.h + 10.0,
        );
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: to_d2d_color(color.with_alpha(0.28 * strength)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.55,
                color: to_d2d_color(color.with_alpha(0.10 * strength)),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: to_d2d_color(color.with_alpha(0.0)),
            },
        ];
        if let Ok(stop_col) = unsafe {
            ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dev.d2d_context,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        } {
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: pt(rect.center_x(), rect.bottom() - 2.0),
                gradientOriginOffset: pt(0.0, 0.0),
                radiusX: (rect.w * 0.54).max(40.0),
                radiusY: 11.0,
            };
            if let Ok(radial) = unsafe {
                self.dev
                    .d2d_context
                    .CreateRadialGradientBrush(&props, None, &stop_col)
            } {
                let d2d_r = to_d2d_rect(spill);
                unsafe {
                    self.dev.d2d_context.FillRectangle(&d2d_r, &radial);
                }
            }
        }
    }

    /// Garis rim bercahaya tipis di tepi kapsul notifikasi (digambar sesudah isi OLED agar tepi menyala tajam).
    pub fn draw_notif_edge_bloom_rim(
        &self,
        rect: RectF,
        radius: f32,
        color: Rgba,
        intensity: f32,
        pulse: f32,
    ) {
        let strength = (intensity * pulse).clamp(0.0, 1.0);
        if strength <= 0.015 {
            return;
        }
        // Rim warna utama + kilau tipis putih hangat di bagian atas
        self.stroke_rounded_rect(
            rect,
            radius,
            1.25,
            color.with_alpha((0.76 * strength).clamp(0.0, 0.92)),
        );
        let warm_highlight = Rgba {
            r: (color.r * 0.65 + 0.35).clamp(0.0, 1.0),
            g: (color.g * 0.65 + 0.35).clamp(0.0, 1.0),
            b: (color.b * 0.65 + 0.35).clamp(0.0, 1.0),
            a: (0.34 * strength).clamp(0.0, 0.55),
        };
        self.stroke_rounded_rect(rect.inset(0.8), (radius - 0.8).max(1.0), 0.7, warm_highlight);
    }

    /// Menjalankan closure di dalam lapisan Direct2D dengan klip sudut membulat & opasitas mulus (`0.0..=1.0`)
    /// serta transformasi skala GPU dari titik tumpu `(pivot_x, pivot_y)` untuk morph buka/tutup Notch yang super halus.
    #[allow(clippy::too_many_arguments)]
    pub fn with_morph_layer<F: FnOnce()>(
        &self,
        clip_rect: RectF,
        clip_radius: f32,
        opacity: f32,
        pivot_x: f32,
        pivot_y: f32,
        scale_x: f32,
        scale_y: f32,
        draw_fn: F,
    ) {
        let op = opacity.clamp(0.0, 1.0);
        if op <= 0.01 {
            return;
        }
        let d2d_clip = to_d2d_rect(clip_rect);
        let rr = D2D1_ROUNDED_RECT {
            rect: d2d_clip,
            radiusX: clip_radius.max(0.0),
            radiusY: clip_radius.max(0.0),
        };
        let geom = unsafe { self.dev.d2d_factory.CreateRoundedRectangleGeometry(&rr).ok() };
        let params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: d2d_clip,
            geometricMask: std::mem::ManuallyDrop::new(geom.map(Into::into)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: windows_numerics::Matrix3x2::identity(),
            opacity: op,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        let sx = scale_x.clamp(0.1, 2.0);
        let sy = scale_y.clamp(0.1, 2.0);
        let mat = windows_numerics::Matrix3x2 {
            M11: sx,
            M12: 0.0,
            M21: 0.0,
            M22: sy,
            M31: pivot_x - pivot_x * sx,
            M32: pivot_y - pivot_y * sy,
        };
        unsafe {
            self.dev.d2d_context.PushLayer(&params, None);
            self.dev.d2d_context.SetTransform(&mat);
        }
        draw_fn();
        unsafe {
            self.dev
                .d2d_context
                .SetTransform(&windows_numerics::Matrix3x2::identity());
            self.dev.d2d_context.PopLayer();
            let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
            let _ = std::mem::ManuallyDrop::into_inner(params.opacityBrush);
        }
    }

    /// Menggambar kontur Apple Lumen Notch dengan kuping cekung 4-busur menyatu bezel atas.
    pub fn draw_attached_notch(
        &self,
        rect: RectF,
        bottom_radius: f32,
        ear_radius: f32,
        fill: Rgba,
        border: Rgba,
    ) {
        let ear = ear_radius.clamp(0.0, rect.h * 0.45);
        let br = bottom_radius.clamp(0.0, rect.h * 0.6);
        let Ok(geo) = (unsafe { self.dev.d2d_factory.CreatePathGeometry() }) else {
            return;
        };
        let Ok(sink) = (unsafe { geo.Open() }) else {
            return;
        };

        let left_ear_start = pt(rect.x - ear, rect.y);
        unsafe {
            sink.BeginFigure(left_ear_start, D2D1_FIGURE_BEGIN_FILLED);
            // Kuping cekung kiri atas (kurva halus ke sisi kiri notch)
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: pt(rect.x, rect.y),
                point2: pt(rect.x, rect.y + ear * 0.45),
                point3: pt(rect.x, rect.y + ear),
            });
            sink.AddLine(pt(rect.x, rect.bottom() - br));
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: pt(rect.x, rect.bottom()),
                point2: pt(rect.x + br * 0.45, rect.bottom()),
                point3: pt(rect.x + br, rect.bottom()),
            });
            sink.AddLine(pt(rect.right() - br, rect.bottom()));
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: pt(rect.right(), rect.bottom()),
                point2: pt(rect.right(), rect.bottom() - br * 0.45),
                point3: pt(rect.right(), rect.bottom() - br),
            });
            sink.AddLine(pt(rect.right(), rect.y + ear));
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: pt(rect.right(), rect.y + ear * 0.45),
                point2: pt(rect.right(), rect.y),
                point3: pt(rect.right() + ear, rect.y),
            });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
        }

        if let Ok(bf) = self.brush(fill) {
            unsafe {
                self.dev.d2d_context.FillGeometry(&geo, &bf, None);
            }
        }
        if let Ok(bs) = self.brush(border) {
            unsafe {
                self.dev.d2d_context.DrawGeometry(&geo, &bs, 1.0, None);
            }
        }
    }

    /// Menggambar Garis Cahaya Bloom tepi atas identik Glass Island (`styles.css` + `v18.css` + `beat_visual.rs`):
    /// 1) `.idle-glow`: halo elips radial jatuh ke bawah dari tepi atas `y = base_rect.y` (`220x8 DIP`),
    /// 2) `.idle-glow::after`: filamen inti 7-stop tipis `2.35 DIP` meruncing di kedua ujung (`y + 0.325`),
    /// 3) `beat_visual`: batang datar ala equalizer `220..396 x 6 DIP` (`((0.9 - |along|)/0.4) * (1 - depth)`) warna hangat beat (`82% glow + 18% #FFD4BA`).
    pub fn draw_bloom_line(
        &self,
        base_rect: RectF,
        beat_rect: RectF,
        beat_alpha: f32,
        color: Rgba,
        opacity: f32,
    ) {
        let op = opacity.clamp(0.0, 1.0);
        if op <= 0.01 || base_rect.w <= 4.0 || base_rect.h <= 1.0 {
            return;
        }
        let scale = (base_rect.h / 8.0).clamp(0.5, 3.0);
        let beat_a = beat_alpha.clamp(0.0, 1.0);
        let active_mix = (beat_a * 1.4).clamp(0.0, 1.0);
        let cx = base_rect.center_x();

        // --- Lapis 1: `.idle-glow` (radial-gradient ellipse 48%..52% x 6..7 DIP di center 50% 1.5 DIP) ---
        let halo_a0 = (0.23 + 0.11 * active_mix) * op;
        let halo_a1 = (0.07 + 0.04 * active_mix) * op;
        let halo_mid = 0.48 + 0.04 * active_mix;
        let halo_stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: to_d2d_color(color.with_alpha(halo_a0)),
            },
            D2D1_GRADIENT_STOP {
                position: halo_mid,
                color: to_d2d_color(color.with_alpha(halo_a1)),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: to_d2d_color(color.with_alpha(0.0)),
            },
        ];
        if let Ok(stop_col) = unsafe {
            ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dev.d2d_context,
                &halo_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        } {
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: pt(cx, base_rect.y + 1.5 * scale),
                gradientOriginOffset: pt(0.0, 0.0),
                radiusX: base_rect.w * (0.48 + 0.04 * active_mix),
                radiusY: (6.0 + 1.0 * active_mix) * scale,
            };
            if let Ok(radial) = unsafe {
                self.dev
                    .d2d_context
                    .CreateRadialGradientBrush(&props, None, &stop_col)
            } {
                let r = to_d2d_rect(base_rect);
                unsafe {
                    self.dev.d2d_context.FillRectangle(&r, &radial);
                }
            }
        }

        // --- Lapis 2: `.idle-glow::after` (filamen inti 2.35 DIP @ y+0.325, linear-gradient 7-stop) ---
        let fil_y = base_rect.y + 0.325 * scale;
        let fil_h = (2.35 * scale).min(base_rect.h);
        let fil_rect = RectF::new(base_rect.x, fil_y, base_rect.w, fil_h);
        let fil_stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: to_d2d_color(color.with_alpha(0.0)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.085,
                color: to_d2d_color(color.with_alpha(0.05 * op)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.24,
                color: to_d2d_color(color.with_alpha(0.53 * op)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.50,
                color: to_d2d_color(color.with_alpha(0.88 * op)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.76,
                color: to_d2d_color(color.with_alpha(0.53 * op)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.915,
                color: to_d2d_color(color.with_alpha(0.05 * op)),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: to_d2d_color(color.with_alpha(0.0)),
            },
        ];
        if let Ok(stop_col) = unsafe {
            ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dev.d2d_context,
                &fil_stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )
        } {
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: pt(fil_rect.x, fil_rect.center_y()),
                endPoint: pt(fil_rect.right(), fil_rect.center_y()),
            };
            if let Ok(linear) = unsafe {
                self.dev
                    .d2d_context
                    .CreateLinearGradientBrush(&props, None, &stop_col)
            } {
                let r = to_d2d_rect(fil_rect);
                unsafe {
                    self.dev.d2d_context.FillRectangle(&r, &linear);
                }
            }
        }

        // --- Lapis 3: `beat_visual.rs` Equalizer Beat Bar (220..396 x 6 DIP @ y = base_rect.y) ---
        if beat_a > 0.004 && beat_rect.w > 4.0 {
            let beat_h = (6.0 * scale).min(beat_rect.h.max(2.0));
            let b_rect = RectF::new(beat_rect.x, beat_rect.y, beat_rect.w, beat_h);
            // Pencampuran warna hangat identik Glass Island: 82% edge-glow + 18% #FFD4BA ([255, 212, 186])
            let warm = Rgba {
                r: (color.r * 0.82 + 1.0 * 0.18).clamp(0.0, 1.0),
                g: (color.g * 0.82 + (212.0 / 255.0) * 0.18).clamp(0.0, 1.0),
                b: (color.b * 0.82 + (186.0 / 255.0) * 0.18).clamp(0.0, 1.0),
                a: 1.0,
            };
            // Profil horizontal ala equalizer: 100% terang di 50% tengah (0.25..0.75), pudar linear ke 0 di 0.05 & 0.95
            let h_stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.05,
                    color: to_d2d_color(warm.with_alpha(0.0)),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.25,
                    color: to_d2d_color(warm.with_alpha(1.0)),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.75,
                    color: to_d2d_color(warm.with_alpha(1.0)),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.95,
                    color: to_d2d_color(warm.with_alpha(0.0)),
                },
            ];
            // Masker vertikal: (1.0 - depth) * beat_alpha * op, jatuh halus dari tepi atas (y=0) ke y=6 DIP
            let v_stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: to_d2d_color(Rgba::from_hex(0xFFFFFF, beat_a * op)),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: to_d2d_color(Rgba::from_hex(0xFFFFFF, 0.0)),
                },
            ];
            if let (Ok(h_col), Ok(v_col)) = unsafe {
                (
                    ID2D1RenderTarget::CreateGradientStopCollection(
                        &self.dev.d2d_context,
                        &h_stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    ),
                    ID2D1RenderTarget::CreateGradientStopCollection(
                        &self.dev.d2d_context,
                        &v_stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    ),
                )
            } {
                let h_props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(b_rect.x, b_rect.y),
                    endPoint: pt(b_rect.right(), b_rect.y),
                };
                let v_props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(b_rect.center_x(), b_rect.y),
                    endPoint: pt(b_rect.center_x(), b_rect.bottom()),
                };
                if let (Ok(h_brush), Ok(v_brush)) = unsafe {
                    (
                        self.dev
                            .d2d_context
                            .CreateLinearGradientBrush(&h_props, None, &h_col),
                        self.dev
                            .d2d_context
                            .CreateLinearGradientBrush(&v_props, None, &v_col),
                    )
                } {
                    let d2d_r = to_d2d_rect(b_rect);
                    let opacity_brush: ID2D1Brush = v_brush.into();
                    let params = D2D1_LAYER_PARAMETERS1 {
                        contentBounds: d2d_r,
                        geometricMask: std::mem::ManuallyDrop::new(None),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: windows_numerics::Matrix3x2::identity(),
                        opacity: 1.0,
                        opacityBrush: std::mem::ManuallyDrop::new(Some(opacity_brush)),
                        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                    };
                    unsafe {
                        self.dev.d2d_context.PushLayer(&params, None);
                        self.dev.d2d_context.FillRectangle(&d2d_r, &h_brush);
                        self.dev.d2d_context.PopLayer();
                        let _ = std::mem::ManuallyDrop::into_inner(params.geometricMask);
                        let _ = std::mem::ManuallyDrop::into_inner(params.opacityBrush);
                    }
                }
            }
        }
    }

    /// Menggambar teks tajam DirectWrite dengan dukungan ellipsis & center vertikal.
    pub fn draw_text(
        &self,
        text: &str,
        rect: RectF,
        size_dip: f32,
        weight: TextWeight,
        align: TextAlign,
        color: Rgba,
    ) {
        self.draw_text_with_valign(text, rect, size_dip, weight, align, true, color);
    }

    pub fn draw_text_top(
        &self,
        text: &str,
        rect: RectF,
        size_dip: f32,
        weight: TextWeight,
        align: TextAlign,
        color: Rgba,
    ) {
        self.draw_text_with_valign(text, rect, size_dip, weight, align, false, color);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_with_valign(
        &self,
        text: &str,
        rect: RectF,
        size_dip: f32,
        weight: TextWeight,
        align: TextAlign,
        center_v: bool,
        color: Rgba,
    ) {
        if text.is_empty() || rect.w <= 1.0 || rect.h <= 1.0 {
            return;
        }
        let (weight_key, dwrite_weight) = match weight {
            TextWeight::Regular => (0u8, DWRITE_FONT_WEIGHT_REGULAR),
            TextWeight::Medium => (1u8, DWRITE_FONT_WEIGHT_MEDIUM),
            TextWeight::SemiBold => (2u8, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            TextWeight::Bold => (3u8, DWRITE_FONT_WEIGHT_BOLD),
        };
        let align_key = match align {
            TextAlign::Left => 0u8,
            TextAlign::Center => 1u8,
            TextAlign::Right => 2u8,
        };
        let size_clamped = size_dip.max(8.0);
        let fmt_key = TextFormatKey {
            weight: weight_key,
            size_tenths: (size_clamped * 10.0).round() as u16,
            align: align_key,
            center_v,
            rtl: self.rtl,
        };
        let Ok(format) =
            self.get_or_create_text_format(fmt_key, "Segoe UI", dwrite_weight, size_clamped, align, center_v)
        else {
            return;
        };
        let Ok(brush) = self.brush(color) else {
            return;
        };
        let utf16: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.dev.d2d_context.DrawText(
                &utf16,
                &format,
                &to_d2d_rect(rect),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn get_or_create_text_format(
        &self,
        key: TextFormatKey,
        family: &str,
        weight: DWRITE_FONT_WEIGHT,
        size_dip: f32,
        align: TextAlign,
        center_v: bool,
    ) -> Result<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat> {
        let cached_hit = self.dev.cached_text_formats.borrow().get(&key).cloned();
        if let Some(cached) = cached_hit {
            return Ok(cached);
        }
        let created = self.create_text_format(family, weight, size_dip, align, center_v)?;
        let mut cache = self.dev.cached_text_formats.borrow_mut();
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(key, created.clone());
        Ok(created)
    }

    fn create_text_format(
        &self,
        family: &str,
        weight: DWRITE_FONT_WEIGHT,
        size_dip: f32,
        align: TextAlign,
        center_v: bool,
    ) -> Result<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat> {
        let family_w = HSTRING::from(family);
        let locale_w = HSTRING::from("id-ID");
        unsafe {
            let fmt = self.dev.dwrite_factory.CreateTextFormat(
                &family_w,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size_dip.max(8.0),
                &locale_w,
            )?;
            let h_align = match (align, self.rtl) {
                (TextAlign::Center, _) => DWRITE_TEXT_ALIGNMENT_CENTER,
                (TextAlign::Left, false) | (TextAlign::Right, true) => {
                    DWRITE_TEXT_ALIGNMENT_LEADING
                }
                (TextAlign::Right, false) | (TextAlign::Left, true) => {
                    DWRITE_TEXT_ALIGNMENT_TRAILING
                }
            };
            fmt.SetTextAlignment(h_align)?;
            fmt.SetParagraphAlignment(if center_v {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            })?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            fmt.SetReadingDirection(if self.rtl {
                DWRITE_READING_DIRECTION_RIGHT_TO_LEFT
            } else {
                DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
            })?;
            if let Ok(ellipsis) = self.dev.dwrite_factory.CreateEllipsisTrimmingSign(&fmt) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trimming, &ellipsis);
            }
            Ok(fmt)
        }
    }

    fn round_stroke_style(&self) -> Result<windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle> {
        let mut slot = self.dev.cached_round_stroke.borrow_mut();
        if let Some(existing) = slot.as_ref() {
            return Ok(existing.clone());
        }
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            ..Default::default()
        };
        let created = unsafe { ID2D1Factory::CreateStrokeStyle(&self.dev.d2d_factory, &props, None)? };
        *slot = Some(created.clone());
        Ok(created)
    }
}

pub fn to_d2d_color(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

pub fn to_d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::OffscreenSurface;

    #[test]
    fn cached_small_bitmap_draws_without_refcell_reborrow_panic() {
        let dev = GraphicsDevice::new_headless_warp().expect("WARP device");
        let surface = OffscreenSurface::new(&dev, 160, 160, 96.0).expect("offscreen surface");
        let bmp = BgraBitmap {
            width: 64,
            height: 64,
            pixels: vec![0x80u8; 64 * 64 * 4],
        };

        surface.begin_draw(&dev);
        let canvas = Canvas::new(&dev, false);
        // Miss pertama: harus insert ke cached_bitmaps tanpa panic `RefCell already borrowed`
        assert!(canvas.draw_bgra_bitmap(&bmp, RectF::new(10.0, 10.0, 64.0, 64.0), 12.0));
        // Hit kedua: mengambil langsung dari cache
        assert!(canvas.draw_bgra_bitmap(&bmp, RectF::new(80.0, 10.0, 64.0, 64.0), 12.0));
        surface.end_draw(&dev).expect("end draw");
        assert_eq!(dev.cached_bitmaps.borrow().len(), 1);
    }
}
