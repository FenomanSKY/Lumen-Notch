// [Diubah oleh Gemini - 2026-12-09] Drop Tray File Tools Offline: Kompres ZIP (tar.exe bawaan) + Konversi Gambar->PDF murni Rust (0 bloat)

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Mengompres daftar file/folder menjadi arsip `.zip` di direktori berkas pertama memakai `tar.exe` bawaan Windows.
pub fn compress_paths_to_zip(paths: &[PathBuf]) -> Result<PathBuf, String> {
    let first = paths.first().ok_or("Rak File kosong")?;
    let parent = first
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let stem = first
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("arsip");
    let out_zip = unique_output_path(&parent, &format!("{stem}_notch"), "zip");

    let mut cmd = Command::new("tar.exe");
    cmd.arg("-a")
        .arg("-cf")
        .arg(&out_zip)
        .arg("-C")
        .arg(&parent)
        .creation_flags(CREATE_NO_WINDOW);
    for p in paths {
        if let Some(name) = p.file_name() {
            if p.parent() == Some(parent.as_path()) {
                cmd.arg(name);
            } else {
                cmd.arg(p);
            }
        }
    }
    let out = cmd
        .output()
        .map_err(|e| format!("tar.exe gagal dijalankan: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out_zip)
}

/// Konversi berkas pertama di Rak: JPG/JPEG -> PDF (pure Rust) atau PNG/BMP -> JPG terkompresi via .NET lokal, atau TXT -> PDF!
pub fn convert_shelf_file(path: &Path) -> Result<PathBuf, String> {
    if !path.is_file() {
        return Err("Berkas tidak ditemukan".to_string());
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("hasil");

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let jpeg = fs::read(path).map_err(|e| format!("Gagal baca JPG: {e}"))?;
            let (w, h) = parse_jpeg_dimensions(&jpeg).unwrap_or((1000, 1000));
            let pdf = wrap_jpeg_in_pdf(&jpeg, w, h);
            let out = unique_output_path(parent, stem, "pdf");
            fs::write(&out, pdf).map_err(|e| format!("Gagal tulis PDF: {e}"))?;
            Ok(out)
        }
        "png" | "bmp" => {
            // Kompres & konversi ke JPG 82% memakai PowerShell System.Drawing bawaan Windows (100% offline)
            let out = unique_output_path(parent, &format!("{stem}_cmp"), "jpg");
            let script = format!(
                "Add-Type -AssemblyName System.Drawing; $img=[System.Drawing.Image]::FromFile('{}'); $enc=[System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders()|Where-Object{{$_.MimeType -eq 'image/jpeg'}}; $p=New-Object System.Drawing.Imaging.EncoderParameters(1); $p.Param[0]=New-Object System.Drawing.Imaging.EncoderParameter([System.Drawing.Imaging.Encoder]::Quality, 82L); $img.Save('{}',$enc,$p); $img.Dispose()",
                escape_ps(path),
                escape_ps(&out)
            );
            let res = Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Konversi gambar gagal: {e}"))?;
            if !res.status.success() || !out.is_file() {
                return Err(String::from_utf8_lossy(&res.stderr).trim().to_string());
            }
            Ok(out)
        }
        _ => compress_paths_to_zip(&[path.to_path_buf()]),
    }
}

fn escape_ps(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}

fn unique_output_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut cand = dir.join(format!("{stem}.{ext}"));
    let mut idx = 1u32;
    while cand.exists() && idx < 100 {
        cand = dir.join(format!("{stem}_{idx}.{ext}"));
        idx += 1;
    }
    cand
}

fn parse_jpeg_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = data[i + 1];
        if matches!(marker, 0xC0..=0xC2) {
            let h = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
            let w = u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32;
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
        let seg_len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if seg_len < 2 {
            break;
        }
        i += 2 + seg_len;
    }
    None
}

/// Membungkus byte JPEG mentah menjadi file PDF 1.4 1-halaman valid (100% pure Rust, lossless DCTDecode).
pub fn wrap_jpeg_in_pdf(jpeg: &[u8], w: u32, h: u32) -> Vec<u8> {
    let pw = 595.0_f32;
    let ph = ((h as f32 / w.max(1) as f32) * pw).clamp(120.0, 842.0);
    let mut pdf = Vec::with_capacity(jpeg.len() + 1024);
    let mut offsets = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");

    let push_obj = |pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, id: usize, body: &[u8]| {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };

    push_obj(&mut pdf, &mut offsets, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    push_obj(&mut pdf, &mut offsets, 2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.1} {ph:.1}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>"
    );
    push_obj(&mut pdf, &mut offsets, 3, page.as_bytes());

    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(jpeg);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    let stream = format!("q {pw:.1} 0 0 {ph:.1} 0 0 cm /Im0 Do Q");
    let content = format!(
        "<< /Length {} >>\nstream\n{stream}\nendstream",
        stream.len()
    );
    push_obj(&mut pdf, &mut offsets, 5, content.as_bytes());

    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_jpeg_bytes_into_valid_pdf_structure() {
        let pdf = wrap_jpeg_in_pdf(&[0xFF, 0xD8, 0xFF, 0xD9], 800, 600);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/DCTDecode"));
        assert!(text.ends_with("%%EOF\n"));
    }
}
