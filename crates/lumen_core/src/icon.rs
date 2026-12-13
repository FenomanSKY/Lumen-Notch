// [Diubah oleh Gemini - 2026-12-13] Generator ikon Lumen / Lumen Notch clean-room murni Rust (latar hitam pekat OLED + sepasang mata idle hijau khas Notch #30D158)

//! Penghasil ikon `.ico` multi-resolusi (`16, 24, 32, 48, 64, 256` px) dan lembar pratinjau QA
//! tanpa dependensi crate luar, sehingga dipakai identik oleh `lumen_app/build.rs` dan unit test.

/// Warna latar OLED hitam pekat ikon Lumen / Lumen Notch.
pub const LUMEN_ICON_BG_RGB: (u8, u8, u8) = (0, 0, 0);
/// Warna hijau idle khas mata Lumen Notch (`#30D158`).
pub const LUMEN_ICON_EYES_GREEN_RGB: (u8, u8, u8) = (48, 209, 88);
/// Resolusi standar yang ditanamkan ke dalam `.ico` Windows.
pub const LUMEN_ICO_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

/// Signed distance untuk persegi panjang membulat berpusat di `(cx, cy)`.
#[inline]
fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let qx = (px - cx).abs() - (half_w - radius);
    let qy = (py - cy).abs() - (half_h - radius);
    let out_d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let in_d = qx.max(qy).min(0.0);
    out_d + in_d - radius
}

/// Mengambil sampel satu piksel RGBA8 `(r, g, b, a)` pada koordinat ternormalisasi `(fx, fy)` dalam `0.0..=1.0`.
/// `px_size` dipakai untuk mengatur lebar anti-aliasing yang tajam di semua ukuran (16px hingga 256px).
pub fn sample_lumen_icon_pixel_sized(fx: f32, fy: f32, px_size: f32) -> (u8, u8, u8, u8) {
    let aa_w = (1.15 / px_size.max(16.0)).clamp(0.004, 0.045);

    // 1. Bentuk squircle latar hitam pekat OLED (#000000)
    let dist_outer = sd_rounded_box(fx, fy, 0.5, 0.5, 0.465, 0.465, 0.225);
    if dist_outer > aa_w {
        return (0, 0, 0, 0);
    }
    let alpha = ((aa_w - dist_outer) / (2.0 * aa_w)).clamp(0.0, 1.0);

    // Latar inti hitam pekat murni (#000000)
    let mut r = f32::from(LUMEN_ICON_BG_RGB.0);
    let mut g = f32::from(LUMEN_ICON_BG_RGB.1);
    let mut b = f32::from(LUMEN_ICON_BG_RGB.2);

    // Bingkai rambut tipis agar tetap tegas di taskbar gelap maupun terang
    let rim_thickness = (0.026_f32).max(1.1 / px_size.max(16.0));
    if dist_outer > -rim_thickness {
        let rim_t = ((dist_outer + rim_thickness) / rim_thickness).clamp(0.0, 1.0);
        // Kilau atas sedikit lebih terasa dibanding tepi bawah
        let top_boost = (1.0 - fy).clamp(0.0, 1.0) * 0.07;
        let rim_strength = (0.11 + top_boost) * rim_t;
        r += 255.0 * rim_strength;
        g += 255.0 * rim_strength;
        b += 255.0 * rim_strength;
    }

    // 2. Sepasang mata idle vertikal membulat warna hijau khas Notch (#30D158)
    // Di ukuran mikro (16px), sedikit perlebar agar kedua mata selalu terbaca super tegas di System Tray
    let small_boost = ((32.0 - px_size) / 16.0).clamp(0.0, 1.0);
    let eye_half_w = 0.078 + 0.014 * small_boost;
    let eye_half_h = 0.168 + 0.012 * small_boost;
    let eye_rad = eye_half_w;
    let eye_cy = 0.50;
    let eye_centers_x = [0.345_f32, 0.655_f32];

    let d_left = sd_rounded_box(fx, fy, eye_centers_x[0], eye_cy, eye_half_w, eye_half_h, eye_rad);
    let d_right = sd_rounded_box(fx, fy, eye_centers_x[1], eye_cy, eye_half_w, eye_half_h, eye_rad);
    let d_eye = d_left.min(d_right);

    // Pendar hijau zamrud sangat halus dekat tepi mata (tidak merusak hitam pekat di pusat/tepi)
    if d_eye > 0.0 && d_eye < 0.095 {
        let glow = (1.0 - d_eye / 0.095).powf(2.6) * 0.24;
        r += f32::from(LUMEN_ICON_EYES_GREEN_RGB.0) * glow;
        g += f32::from(LUMEN_ICON_EYES_GREEN_RGB.1) * glow;
        b += f32::from(LUMEN_ICON_EYES_GREEN_RGB.2) * glow;
    }

    // Isi mata hijau menyala + gradien vertikal halus + kilau spekular putih mikro di kiri atas mata
    if d_eye < aa_w {
        let eye_cov = ((aa_w - d_eye) / (2.0 * aa_w)).clamp(0.0, 1.0);
        let grad_t = ((fy - (eye_cy - eye_half_h)) / (2.0 * eye_half_h)).clamp(0.0, 1.0);
        // Atas sedikit lebih cerah (#3CE068) -> bawah hijau solid khas Notch (#28C450)
        let mut er = 60.0 * (1.0 - grad_t) + 38.0 * grad_t;
        let mut eg = 224.0 * (1.0 - grad_t) + 196.0 * grad_t;
        let mut eb = 104.0 * (1.0 - grad_t) + 78.0 * grad_t;

        // Titik kilau putih mikro khas mata hidup (hilangkan di ukuran sangat kecil < 24px agar tidak tampak seperti noise)
        if px_size >= 24.0 {
            let glint_r = 0.025;
            let gx_off = -eye_half_w * 0.26;
            let gy_off = -eye_half_h * 0.44;
            for &ecx in &eye_centers_x {
                let gd = ((fx - (ecx + gx_off)).powi(2) + (fy - (eye_cy + gy_off)).powi(2)).sqrt();
                if gd < glint_r + aa_w {
                    let gcov = ((glint_r + aa_w - gd) / (2.0 * aa_w)).clamp(0.0, 1.0) * 0.88;
                    er = er * (1.0 - gcov) + 255.0 * gcov;
                    eg = eg * (1.0 - gcov) + 255.0 * gcov;
                    eb = eb * (1.0 - gcov) + 255.0 * gcov;
                }
            }
        }

        r = r * (1.0 - eye_cov) + er * eye_cov;
        g = g * (1.0 - eye_cov) + eg * eye_cov;
        b = b * (1.0 - eye_cov) + eb * eye_cov;
    }

    (
        r.clamp(0.0, 255.0).round() as u8,
        g.clamp(0.0, 255.0).round() as u8,
        b.clamp(0.0, 255.0).round() as u8,
        (alpha * 255.0).round() as u8,
    )
}

/// Sampel piksel standar pada resolusi 64px (helper ringkas).
#[allow(dead_code)]
pub fn sample_lumen_icon_pixel(fx: f32, fy: f32) -> (u8, u8, u8, u8) {
    sample_lumen_icon_pixel_sized(fx, fy, 64.0)
}

/// Membuat berkas `.ico` Windows valid (DIB 32-bit BGRA + AND mask) untuk semua ukuran `sizes`.
pub fn generate_lumen_ico(sizes: &[u32]) -> Vec<u8> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        images.push((sz, render_icon_dib(sz)));
    }

    let count = images.len() as u16;
    let mut out = Vec::new();
    // ICONDIR header (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // Type 1 = ICO
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (images.len() as u32) * 16;
    for (sz, dib) in &images {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        out.push(dim); // width (0 = 256)
        out.push(dim); // height (0 = 256)
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += dib.len() as u32;
    }
    for (_, dib) in images {
        out.extend_from_slice(&dib);
    }
    out
}

fn render_icon_dib(sz: u32) -> Vec<u8> {
    let w = sz as usize;
    let h = sz as usize;
    let mask_stride = w.div_ceil(32) * 4;
    let mut dib = Vec::with_capacity(40 + w * h * 4 + mask_stride * h);

    // BITMAPINFOHEADER (height = 2 * h untuk XOR + AND mask)
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(sz as i32).to_le_bytes());
    dib.extend_from_slice(&((sz * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    dib.extend_from_slice(&((w * h * 4) as u32).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    let fsz = sz as f32;
    // Supersampling 2x2 pada ukuran kecil (<= 64) untuk hasil sangat halus tanpa gerigi
    let ss = if sz <= 64 { 2usize } else { 1usize };
    let inv_ss2 = 1.0 / ((ss * ss) as f32);

    // Bottom-up BGRA rows
    for y in (0..h).rev() {
        for x in 0..w {
            let (r, g, b, a) = if ss == 1 {
                sample_lumen_icon_pixel_sized((x as f32 + 0.5) / fsz, (y as f32 + 0.5) / fsz, fsz)
            } else {
                let mut sr = 0.0_f32;
                let mut sg = 0.0_f32;
                let mut sb = 0.0_f32;
                let mut sa = 0.0_f32;
                for sy in 0..ss {
                    for sx in 0..ss {
                        let fx = (x as f32 + (sx as f32 + 0.5) / (ss as f32)) / fsz;
                        let fy = (y as f32 + (sy as f32 + 0.5) / (ss as f32)) / fsz;
                        let (pr, pg, pb, pa) = sample_lumen_icon_pixel_sized(fx, fy, fsz);
                        let af = f32::from(pa) / 255.0;
                        sr += f32::from(pr) * af;
                        sg += f32::from(pg) * af;
                        sb += f32::from(pb) * af;
                        sa += af;
                    }
                }
                let avg_a = (sa * inv_ss2).clamp(0.0, 1.0);
                if avg_a > 0.001 {
                    let inv_a = 1.0 / (sa.max(0.001));
                    (
                        (sr * inv_a).clamp(0.0, 255.0).round() as u8,
                        (sg * inv_a).clamp(0.0, 255.0).round() as u8,
                        (sb * inv_a).clamp(0.0, 255.0).round() as u8,
                        (avg_a * 255.0).round() as u8,
                    )
                } else {
                    (0, 0, 0, 0)
                }
            };
            dib.push(b);
            dib.push(g);
            dib.push(r);
            dib.push(a);
        }
    }
    // AND mask (semua 0; Windows memakai kanal alpha 32-bit penuh)
    dib.resize(dib.len() + mask_stride * h, 0u8);
    dib
}

/// Merender lembar pratinjau visual QA (premultiplied BGRA8, 640x360) menampilkan ikon pada ukuran
/// `256`, `64`, `32`, `16` px di atas latar gelap (baris atas) dan terang (baris bawah).
#[allow(dead_code)]
pub fn render_icon_preview_sheet_pbgra() -> (u32, u32, Vec<u8>) {
    let w: usize = 640;
    let h: usize = 360;
    let mut buf = vec![0u8; w * h * 4];

    // Isi latar atas gelap (#14161B) & latar bawah terang (#EFF1F5)
    for y in 0..h {
        let (br, bg, bb) = if y < h / 2 {
            (20u8, 22u8, 27u8)
        } else {
            (239u8, 241u8, 245u8)
        };
        for x in 0..w {
            let idx = (y * w + x) * 4;
            buf[idx] = bb;
            buf[idx + 1] = bg;
            buf[idx + 2] = br;
            buf[idx + 3] = 255;
        }
    }

    let blit_icon = |buf: &mut [u8], ox: usize, oy: usize, sz: usize| {
        let fsz = sz as f32;
        for py in 0..sz {
            for px in 0..sz {
                let (r, g, b, a) =
                    sample_lumen_icon_pixel_sized((px as f32 + 0.5) / fsz, (py as f32 + 0.5) / fsz, fsz);
                let dx = ox + px;
                let dy = oy + py;
                if dx >= w || dy >= h {
                    continue;
                }
                let af = f32::from(a) / 255.0;
                let idx = (dy * w + dx) * 4;
                let db = f32::from(buf[idx]);
                let dg = f32::from(buf[idx + 1]);
                let dr = f32::from(buf[idx + 2]);
                buf[idx] = (f32::from(b) * af + db * (1.0 - af)).round() as u8;
                buf[idx + 1] = (f32::from(g) * af + dg * (1.0 - af)).round() as u8;
                buf[idx + 2] = (f32::from(r) * af + dr * (1.0 - af)).round() as u8;
                buf[idx + 3] = 255;
            }
        }
    };

    // Baris atas (latar gelap): 144px besar, 64px, 48px, 32px, 24px, 16px
    let specs: [(usize, usize); 6] = [
        (36, 144),
        (214, 64),
        (308, 48),
        (386, 32),
        (448, 24),
        (502, 16),
    ];
    for (x, sz) in specs {
        let y_dark = (h / 4).saturating_sub(sz / 2);
        let y_light = (3 * h / 4).saturating_sub(sz / 2);
        blit_icon(&mut buf, x, y_dark, sz);
        blit_icon(&mut buf, x, y_light, sz);
    }

    (w as u32, h as u32, buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_contains_six_standard_sizes_with_valid_header() {
        let ico = generate_lumen_ico(&LUMEN_ICO_SIZES);
        assert!(ico.len() > 6 + 6 * 16);
        assert_eq!(u16::from_le_bytes([ico[0], ico[1]]), 0);
        assert_eq!(u16::from_le_bytes([ico[2], ico[3]]), 1);
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 6);

        let expected_dims = [16u8, 24, 32, 48, 64, 0]; // 256 dienkode sebagai 0 di ICONDIRENTRY
        for (i, &exp) in expected_dims.iter().enumerate() {
            let entry = 6 + i * 16;
            assert_eq!(ico[entry], exp, "width entry {i}");
            assert_eq!(ico[entry + 1], exp, "height entry {i}");
            assert_eq!(u16::from_le_bytes([ico[entry + 6], ico[entry + 7]]), 32);
        }
    }

    #[test]
    fn icon_center_background_is_pure_oled_black() {
        for (fx, fy) in [(0.50, 0.50), (0.50, 0.20), (0.50, 0.80)] {
            let (r, g, b, a) = sample_lumen_icon_pixel_sized(fx, fy, 64.0);
            assert_eq!(a, 255, "latar harus solid di ({fx},{fy})");
            assert!(
                r <= 12 && g <= 18 && b <= 12,
                "latar harus hitam pekat OLED di ({fx},{fy}), dapat ({r},{g},{b})"
            );
        }
    }

    #[test]
    fn icon_left_and_right_eyes_are_symmetric_signature_green() {
        let left = sample_lumen_icon_pixel_sized(0.345, 0.52, 64.0);
        let right = sample_lumen_icon_pixel_sized(0.655, 0.52, 64.0);
        assert_eq!(left.3, 255);
        assert_eq!(right.3, 255);
        assert_eq!(left, right, "mata kiri & kanan harus simetris identik");
        assert!(
            left.1 >= 180 && left.1 > left.0 + 80 && left.1 > left.2 + 60,
            "mata harus hijau khas idle Notch (#30D158), dapat {:?}",
            left
        );
    }

    #[test]
    fn icon_corners_are_fully_transparent() {
        for (fx, fy) in [(0.02, 0.02), (0.98, 0.02), (0.02, 0.98), (0.98, 0.98)] {
            let (_, _, _, a) = sample_lumen_icon_pixel_sized(fx, fy, 64.0);
            assert_eq!(a, 0, "sudut luar squircle harus transparan di ({fx},{fy})");
        }
    }
}
