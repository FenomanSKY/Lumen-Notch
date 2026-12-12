// [Diubah oleh Gemini - 2026-12-13] Pemantau & Penulis Clipboard Teks + Berkas (CF_HDROP) Win32 Anti-Miss, Anti-Leak, & Sadar Privasi Password Manager

use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

const CF_UNICODETEXT_ID: u32 = 13;
const CF_HDROP_ID: u32 = 15;
const OPEN_CLIPBOARD_RETRIES: usize = 4;
const OPEN_CLIPBOARD_BACKOFF_MS: u64 = 8;
const MAX_CLIP_UTF16_UNITS: usize = 8_192;

/// Konten baru yang terdeteksi dari clipboard Windows (teks atau daftar file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardContent {
    Text(String),
    Files(Vec<String>),
}

/// Menentukan nilai `last_seq` baru setelah upaya baca clipboard.
/// Jika `OpenClipboard` gagal (`open_ok = false`), `last_seq` TIDAK boleh maju agar `Ctrl+C` dicoba ulang pada siklus berikutnya!
#[inline]
pub fn next_sequence_after_attempt(last_seq: u32, observed_seq: u32, open_ok: bool) -> u32 {
    if open_ok {
        observed_seq
    } else {
        last_seq
    }
}

/// Mencoba membuka clipboard Windows dengan retry mikro agar tidak kalah balapan dengan Explorer/Chrome/VS Code.
fn open_clipboard_with_retry() -> bool {
    for attempt in 0..OPEN_CLIPBOARD_RETRIES {
        if unsafe { OpenClipboard(None).is_ok() } {
            return true;
        }
        if attempt + 1 < OPEN_CLIPBOARD_RETRIES {
            thread::sleep(Duration::from_millis(OPEN_CLIPBOARD_BACKOFF_MS));
        }
    }
    false
}

/// Membentuk payload byte mentah `CF_HDROP` (`DROPFILES` 20-byte + path UTF-16LE dipisah NUL + NUL ganda penutup).
pub fn build_hdrop_payload(paths: &[PathBuf]) -> Option<Vec<u8>> {
    let valid: Vec<String> = paths
        .iter()
        .filter_map(|p| {
            let s = p.to_string_lossy().trim().to_string();
            (!s.is_empty()).then_some(s)
        })
        .collect();
    if valid.is_empty() {
        return None;
    }

    // Struktur Win32 DROPFILES (20 byte):
    // pFiles: u32 = 20, pt.x: i32 = 0, pt.y: i32 = 0, fNC: i32 = 0, fWide: i32 = 1
    let mut bytes = Vec::with_capacity(20 + valid.len() * 64);
    bytes.extend_from_slice(&20u32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&1i32.to_le_bytes());

    for p in &valid {
        for unit in p.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    // Penutup NUL ganda UTF-16
    bytes.extend_from_slice(&0u16.to_le_bytes());
    Some(bytes)
}

/// Mengurai baris teks (termasuk hasil "Copy as path" Windows Explorer yang dibungkus tanda kutip) menjadi daftar path valid di disk.
pub fn extract_existing_paths_from_text(raw: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let candidate = line.trim().trim_matches('"').trim();
        if candidate.is_empty() || candidate.len() > 1024 {
            continue;
        }
        let pb = PathBuf::from(candidate);
        if pb.is_absolute() && pb.exists() && !out.iter().any(|x: &PathBuf| x == &pb) {
            out.push(pb);
        }
    }
    out
}

pub struct ClipboardMonitor {
    last_seq: u32,
    fmt_exclude_monitor: u32,
    fmt_can_history: u32,
}

impl Default for ClipboardMonitor {
    fn default() -> Self {
        let fmt_exclude_monitor =
            unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
        let fmt_can_history =
            unsafe { RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) };
        Self {
            // Mulai dari 0 agar konten non-sensitif yang sudah ada saat startup langsung tertangkap pada poll pertama
            last_seq: 0,
            fmt_exclude_monitor,
            fmt_can_history,
        }
    }
}

impl ClipboardMonitor {
    /// Cek sangat ringan (1 syscall `GetClipboardSequenceNumber`, 0 lock, 0 alokasi) apakah clipboard berubah.
    pub fn has_changed(&self) -> bool {
        let seq = unsafe { GetClipboardSequenceNumber() };
        seq != 0 && seq != self.last_seq
    }

    /// Menyelaraskan `last_seq` tepat setelah aplikasi sendiri menulis ke clipboard agar tidak memicu echo ganda.
    pub fn sync_sequence(&mut self) {
        self.last_seq = unsafe { GetClipboardSequenceNumber() };
    }

    /// Mengembalikan konten baru (`Files` atau `Text`) hanya jika urutan clipboard berubah DAN bukan konten sensitif password manager.
    pub fn poll_new_content(&mut self) -> Option<ClipboardContent> {
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq == 0 || seq == self.last_seq {
            return None;
        }

        let has_hdrop = unsafe { IsClipboardFormatAvailable(CF_HDROP_ID).is_ok() };
        let has_text = unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT_ID).is_ok() };
        if !has_hdrop && !has_text {
            self.last_seq = seq;
            return None;
        }
        if self.fmt_exclude_monitor != 0
            && unsafe { IsClipboardFormatAvailable(self.fmt_exclude_monitor).is_ok() }
        {
            self.last_seq = seq;
            return None;
        }

        let open_ok = open_clipboard_with_retry();
        self.last_seq = next_sequence_after_attempt(self.last_seq, seq, open_ok);
        if !open_ok {
            return None;
        }
        let result = unsafe { self.read_open_clipboard_unlocked(has_hdrop, has_text) };
        unsafe {
            let _ = CloseClipboard();
        }
        result
    }

    /// Membaca konten clipboard Windows saat ini secara langsung tanpa menunggu perubahan sequence (tetap menghormati password manager).
    pub fn read_current_content(&self) -> Option<ClipboardContent> {
        let has_hdrop = unsafe { IsClipboardFormatAvailable(CF_HDROP_ID).is_ok() };
        let has_text = unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT_ID).is_ok() };
        if !has_hdrop && !has_text {
            return None;
        }
        if self.fmt_exclude_monitor != 0
            && unsafe { IsClipboardFormatAvailable(self.fmt_exclude_monitor).is_ok() }
        {
            return None;
        }
        if !open_clipboard_with_retry() {
            return None;
        }
        let result = unsafe { self.read_open_clipboard_unlocked(has_hdrop, has_text) };
        unsafe {
            let _ = CloseClipboard();
        }
        result
    }

    /// Pembungkus kompatibilitas untuk kode yang hanya meminta teks baru.
    pub fn poll_new_text(&mut self) -> Option<String> {
        match self.poll_new_content() {
            Some(ClipboardContent::Text(s)) => Some(s),
            _ => None,
        }
    }

    unsafe fn read_open_clipboard_unlocked(
        &self,
        has_hdrop: bool,
        has_text: bool,
    ) -> Option<ClipboardContent> {
        if self.fmt_can_history != 0 && IsClipboardFormatAvailable(self.fmt_can_history).is_ok() {
            if let Ok(h) = GetClipboardData(self.fmt_can_history) {
                let ptr = GlobalLock(HGLOBAL(h.0)) as *const u32;
                if !ptr.is_null() {
                    let allow = *ptr;
                    let _ = GlobalUnlock(HGLOBAL(h.0));
                    if allow == 0 {
                        return None;
                    }
                }
            }
        }

        // Prioritaskan CF_HDROP (Copy File di Explorer) sebelum CF_UNICODETEXT
        if has_hdrop {
            if let Ok(h) = GetClipboardData(CF_HDROP_ID) {
                let hdrop = HDROP(h.0);
                let count = DragQueryFileW(hdrop, u32::MAX, None);
                if count > 0 {
                    let mut paths = Vec::with_capacity((count as usize).min(64));
                    for i in 0..count.min(64) {
                        let len = DragQueryFileW(hdrop, i, None);
                        if len > 0 {
                            let mut buf = vec![0u16; (len as usize) + 1];
                            let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                            if copied > 0 {
                                paths.push(String::from_utf16_lossy(&buf[..copied as usize]));
                            }
                        }
                    }
                    if !paths.is_empty() {
                        return Some(ClipboardContent::Files(paths));
                    }
                }
            }
        }

        if has_text {
            let h = GetClipboardData(CF_UNICODETEXT_ID).ok()?;
            let ptr = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < MAX_CLIP_UTF16_UNITS && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(HGLOBAL(h.0));
            return Some(ClipboardContent::Text(text));
        }

        None
    }
}

/// Membaca teks clipboard Windows saat ini secara langsung (mis. untuk `Ctrl+V` instan di input inline).
pub fn read_clipboard_text_now() -> Option<String> {
    let mon = ClipboardMonitor::default();
    match mon.read_current_content() {
        Some(ClipboardContent::Text(s)) if !s.trim().is_empty() => Some(s),
        _ => None,
    }
}

/// Menyalin teks ke clipboard Windows (dengan retry `OpenClipboard` + `GlobalFree` anti-leak saat gagal).
pub fn copy_text_to_clipboard(text: &str) -> bool {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    let bytes = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            return false;
        };
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            let _ = GlobalFree(Some(hmem));
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        let _ = GlobalUnlock(hmem);

        if !open_clipboard_with_retry() {
            let _ = GlobalFree(Some(hmem));
            return false;
        }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(CF_UNICODETEXT_ID, Some(HANDLE(hmem.0))).is_ok();
        let _ = CloseClipboard();
        if !ok {
            let _ = GlobalFree(Some(hmem));
        }
        ok
    }
}

/// Menyalin satu atau banyak berkas ke clipboard Windows sebagai `CF_HDROP` (siap langsung `Ctrl+V` ke Explorer, WhatsApp, Discord, dll.).
pub fn copy_files_to_clipboard(paths: &[PathBuf]) -> Result<usize, String> {
    let existing: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
    if existing.is_empty() {
        return Err("Berkas tidak ditemukan di disk".to_string());
    }
    let Some(payload) = build_hdrop_payload(&existing) else {
        return Err("Daftar berkas kosong".to_string());
    };

    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, payload.len())
            .map_err(|_| "Gagal mengalokasikan memori clipboard".to_string())?;
        let dst = GlobalLock(hmem) as *mut u8;
        if dst.is_null() {
            let _ = GlobalFree(Some(hmem));
            return Err("Gagal mengunci memori clipboard".to_string());
        }
        std::ptr::copy_nonoverlapping(payload.as_ptr(), dst, payload.len());
        let _ = GlobalUnlock(hmem);

        if !open_clipboard_with_retry() {
            let _ = GlobalFree(Some(hmem));
            return Err("Clipboard sedang dikunci aplikasi lain — coba lagi".to_string());
        }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(CF_HDROP_ID, Some(HANDLE(hmem.0))).is_ok();
        let _ = CloseClipboard();
        if !ok {
            let _ = GlobalFree(Some(hmem));
            return Err("Gagal menulis CF_HDROP ke clipboard Windows".to_string());
        }
    }
    Ok(existing.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn sequence_does_not_advance_when_open_clipboard_fails() {
        // Bug lama: last_seq terlanjur diperbarui walau OpenClipboard gagal -> Ctrl+C hilang permanen.
        assert_eq!(next_sequence_after_attempt(10, 15, false), 10);
        assert_eq!(next_sequence_after_attempt(10, 15, true), 15);
    }

    #[test]
    fn hdrop_payload_encodes_dropfiles_header_and_double_null_utf16() {
        let paths = vec![
            PathBuf::from("C:\\Data\\a.txt"),
            PathBuf::from("C:\\Data\\b c.pdf"),
        ];
        let buf = build_hdrop_payload(&paths).expect("payload CF_HDROP valid");
        assert!(buf.len() >= 20 + 4);
        let p_files = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let f_wide = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
        assert_eq!(p_files, 20, "DROPFILES.pFiles harus tepat 20 byte");
        assert_eq!(f_wide, 1, "DROPFILES.fWide harus 1 (UTF-16)");
        // Akhiran wajib double-null UTF-16 (0x0000, 0x0000)
        assert_eq!(&buf[buf.len() - 4..], &[0, 0, 0, 0]);
    }

    #[test]
    fn parses_quoted_copy_as_path_lines_for_existing_files() {
        let tmp = std::env::temp_dir().join("notch_clip_path_test.tmp");
        let _ = std::fs::write(&tmp, b"ok");
        let raw = format!("\"{}\"\r\n", tmp.display());
        let parsed = extract_existing_paths_from_text(&raw);
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(parsed, vec![tmp]);
    }
}
