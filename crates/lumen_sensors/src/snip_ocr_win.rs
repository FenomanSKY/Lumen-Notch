// [Diubah oleh Gemini - 2026-12-09] Screen Snip (BitBlt) + WinRT OCR Lokal + Color Picker Piksel + Procedural Wallpaper Generator (100% Native Windows)

use lumen_core::dock::WallpaperKind;
use std::fs;
use std::path::PathBuf;
use windows::core::{HSTRING, PCWSTR};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetPixel, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN,
    SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
};

/// Mengambil warna piksel `#RRGGBB` tepat di posisi kursor saat ini.
pub fn sample_cursor_pixel_hex() -> Option<(String, u8, u8, u8)> {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return None;
        }
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return None;
        }
        let colorref = GetPixel(hdc, pt.x, pt.y).0;
        let _ = ReleaseDC(None, hdc);
        if colorref == 0xFFFF_FFFF {
            return None;
        }
        let r = (colorref & 0xFF) as u8;
        let g = ((colorref >> 8) & 0xFF) as u8;
        let b = ((colorref >> 16) & 0xFF) as u8;
        Some((format!("#{r:02X}{g:02X}{b:02X}"), r, g, b))
    }
}

/// Menangkap layar utama via GDI `BitBlt` menjadi BGRA8 + menyimpan ke `Pictures\Screenshots\Lumen_*.bmp` + menjalankan WinRT `Windows.Media.Ocr` lokal!
pub fn capture_screen_and_ocr() -> Result<(PathBuf, String), String> {
    let (w, h, bgra) = capture_primary_screen_bgra()?;
    let out_dir = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Pictures")
        .join("Screenshots");
    let _ = fs::create_dir_all(&out_dir);
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let out_path = out_dir.join(format!("Lumen_{stamp}.bmp"));
    let bmp = encode_bmp_24_from_bgra(w, h, &bgra);
    fs::write(&out_path, bmp).map_err(|e| format!("Gagal simpan tangkapan layar: {e}"))?;

    let ocr_text = run_winrt_ocr_bgra(w, h, &bgra).unwrap_or_default();
    Ok((out_path, ocr_text))
}

/// Menangkap seluruh layar utama menjadi piksel BGRA8 top-down (dipakai untuk overlay interaktif Snip & Color Loupe).
pub fn capture_primary_screen_bgra() -> Result<(u32, u32, Vec<u8>), String> {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN).max(1);
        let h = GetSystemMetrics(SM_CYSCREEN).max(1);
        let hdc_screen = GetDC(None);
        if hdc_screen.is_invalid() {
            return Err("GetDC layar gagal".to_string());
        }
        let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
        let hbmp = CreateCompatibleBitmap(hdc_screen, w, h);
        let old = SelectObject(hdc_mem, hbmp.into());
        let ok = BitBlt(hdc_mem, 0, 0, w, h, Some(hdc_screen), 0, 0, SRCCOPY).is_ok();

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        if ok {
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let _ = GetDIBits(
                hdc_mem,
                hbmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr().cast()),
                &mut bi,
                DIB_RGB_COLORS,
            );
        }

        let _ = SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbmp.into());
        let _ = DeleteDC(hdc_mem);
        let _ = ReleaseDC(None, hdc_screen);

        if !ok {
            return Err("BitBlt layar gagal".to_string());
        }
        Ok((w as u32, h as u32, bgra))
    }
}

/// Memotong wilayah pilihan pengguna dari tangkapan layar BGRA, menyimpan ke `Pictures\Screenshots`, & menjalankan WinRT OCR lokal.
pub fn crop_save_and_ocr_region(
    screen_w: u32,
    screen_h: u32,
    screen_bgra: &[u8],
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<(PathBuf, String), String> {
    if screen_w == 0 || screen_h == 0 || screen_bgra.len() < (screen_w * screen_h * 4) as usize {
        return Err("Buffer tangkapan layar tidak valid".to_string());
    }
    let rx = x.min(screen_w.saturating_sub(1));
    let ry = y.min(screen_h.saturating_sub(1));
    let rw = w.max(4).min(screen_w.saturating_sub(rx));
    let rh = h.max(4).min(screen_h.saturating_sub(ry));
    let mut cropped = vec![0u8; (rw as usize) * (rh as usize) * 4];
    for row in 0..rh {
        let src_start = (((ry + row) * screen_w + rx) * 4) as usize;
        let dst_start = ((row * rw) * 4) as usize;
        let len = (rw * 4) as usize;
        cropped[dst_start..dst_start + len].copy_from_slice(&screen_bgra[src_start..src_start + len]);
    }
    let out_dir = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Pictures")
        .join("Screenshots");
    let _ = fs::create_dir_all(&out_dir);
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let out_path = out_dir.join(format!("Lumen_Snip_{stamp}.bmp"));
    let bmp = encode_bmp_24_from_bgra(rw, rh, &cropped);
    fs::write(&out_path, bmp).map_err(|e| format!("Gagal simpan potongan layar: {e}"))?;
    let ocr_text = run_winrt_ocr_bgra(rw, rh, &cropped).unwrap_or_default();
    Ok((out_path, ocr_text))
}

fn run_winrt_ocr_bgra(w: u32, h: u32, bgra: &[u8]) -> Result<String, String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("WinRT OcrEngine tidak tersedia: {e}"))?;
    let writer = DataWriter::new().map_err(|e| e.to_string())?;
    writer.WriteBytes(bgra).map_err(|e| e.to_string())?;
    let ibuf = writer.DetachBuffer().map_err(|e| e.to_string())?;
    let sb = SoftwareBitmap::CreateCopyFromBuffer(
        &ibuf,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
    )
    .map_err(|e| e.to_string())?;
    let op = engine.RecognizeAsync(&sb).map_err(|e| e.to_string())?;
    let res = op.join().map_err(|e| e.to_string())?;
    let text = res.Text().map_err(|e| e.to_string())?.to_string();
    Ok(text.trim().to_string())
}

/// Menghasilkan wallpaper prosedural resolusi 1920x1080 dengan opsi grain halus & menerapkannya sebagai wallpaper Windows.
pub fn generate_and_apply_wallpaper(kind: WallpaperKind, with_grain: bool) -> Result<PathBuf, String> {
    let (w, h) = (1920u32, 1080u32);
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut seed = 0x517C_C1B7_u32;

    for y in 0..h {
        let fy = (y as f32) / (h as f32);
        for x in 0..w {
            let fx = (x as f32) / (w as f32);
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = if with_grain {
                (((seed >> 24) as f32) / 255.0 - 0.5) * 6.0
            } else {
                0.0
            };

            let (r, g, b) = match kind {
                WallpaperKind::AuroraObsidian => {
                    let wave = ((fx * 3.8 + fy * 1.4).sin() * 0.5 + 0.5).powf(2.0);
                    let glow = (1.0 - ((fx - 0.52).powi(2) + (fy - 0.36).powi(2)).sqrt() * 1.5).max(0.0);
                    (
                        10.0 + glow * 24.0 + wave * 14.0,
                        14.0 + glow * 58.0 + wave * 28.0,
                        24.0 + glow * 96.0 + wave * 42.0,
                    )
                }
                WallpaperKind::EmeraldMist => {
                    let orb = (1.0 - ((fx - 0.35).powi(2) + (fy - 0.45).powi(2)).sqrt() * 1.35).max(0.0);
                    let orb2 = (1.0 - ((fx - 0.72).powi(2) + (fy - 0.62).powi(2)).sqrt() * 1.4).max(0.0);
                    (
                        8.0 + orb * 16.0 + orb2 * 22.0,
                        22.0 + orb * 78.0 + orb2 * 44.0,
                        24.0 + orb * 62.0 + orb2 * 58.0,
                    )
                }
                WallpaperKind::WarmDusk => {
                    let horizon = (1.0 - (fy - 0.68).abs() * 2.2).max(0.0);
                    (
                        18.0 + horizon * 118.0 + fx * 18.0,
                        16.0 + horizon * 54.0 + (1.0 - fy) * 14.0,
                        28.0 + (1.0 - fy) * 46.0 + horizon * 24.0,
                    )
                }
                WallpaperKind::GeometricGrid => {
                    let gx = ((x % 64) == 0 || (y % 64) == 0) as u8 as f32;
                    let diag = (((x + y) / 96) % 2) as f32 * 8.0;
                    (
                        14.0 + diag + gx * 18.0,
                        17.0 + diag + gx * 22.0,
                        24.0 + diag * 1.4 + gx * 30.0,
                    )
                }
            };

            let idx = ((y * w + x) as usize) * 4;
            bgra[idx] = (b + grain).clamp(0.0, 255.0) as u8;
            bgra[idx + 1] = (g + grain).clamp(0.0, 255.0) as u8;
            bgra[idx + 2] = (r + grain).clamp(0.0, 255.0) as u8;
            bgra[idx + 3] = 255;
        }
    }

    let out_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Lumen")
        .join("wallpapers");
    let _ = fs::create_dir_all(&out_dir);
    let out_path = out_dir.join(format!("procedural_{:?}.bmp", kind));
    let bmp = encode_bmp_24_from_bgra(w, h, &bgra);
    fs::write(&out_path, bmp).map_err(|e| format!("Gagal tulis wallpaper: {e}"))?;

    let path_h = HSTRING::from(out_path.as_os_str());
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(PCWSTR(path_h.as_ptr()).0 as *mut core::ffi::c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
    Ok(out_path)
}

/// Encode BGRA8 top-down menjadi file BMP 24-bit standar (instan, 0 dependensi, didukung penuh Windows Wallpaper & Explorer).
pub fn encode_bmp_24_from_bgra(w: u32, h: u32, bgra: &[u8]) -> Vec<u8> {
    let row_stride = ((w * 3 + 3) & !3) as usize;
    let img_bytes = row_stride * (h as usize);
    let file_size = 54 + img_bytes;
    let mut out = vec![0u8; file_size];
    out[0] = b'B';
    out[1] = b'M';
    out[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
    out[10..14].copy_from_slice(&54u32.to_le_bytes());
    out[14..18].copy_from_slice(&40u32.to_le_bytes());
    out[18..22].copy_from_slice(&(w as i32).to_le_bytes());
    out[22..26].copy_from_slice(&(h as i32).to_le_bytes());
    out[26..28].copy_from_slice(&1u16.to_le_bytes());
    out[28..30].copy_from_slice(&24u16.to_le_bytes());
    out[34..38].copy_from_slice(&(img_bytes as u32).to_le_bytes());

    for y in 0..(h as usize) {
        let dst_row = 54 + ((h as usize) - 1 - y) * row_stride;
        let src_row = y * (w as usize) * 4;
        for x in 0..(w as usize) {
            let s = src_row + x * 4;
            let d = dst_row + x * 3;
            if s + 2 < bgra.len() && d + 2 < out.len() {
                out[d] = bgra[s];
                out[d + 1] = bgra[s + 1];
                out[d + 2] = bgra[s + 2];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_24bit_bmp_header() {
        let bgra = vec![255u8; 4 * 4 * 4];
        let bmp = encode_bmp_24_from_bgra(4, 4, &bgra);
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(bmp.len(), 54 + 12 * 4);
    }
}
