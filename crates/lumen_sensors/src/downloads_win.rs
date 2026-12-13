// [Diubah oleh Gemini - 2026-12-08] Pemantau Unduhan Browser Live di folder %USERPROFILE%\Downloads

use lumen_core::navigation::DownloadStatusItem;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn is_active_download_ext(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".crdownload")
        || lower.ends_with(".part")
        || lower.ends_with(".opdownload")
        || lower.ends_with(".tmp")
}

pub fn scan_downloads_dir(dir: &Path) -> Vec<DownloadStatusItem> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut rows: Vec<(bool, SystemTime, DownloadStatusItem)> = Vec::new();
    for ent in rd.flatten() {
        let Ok(meta) = ent.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let active = is_active_download_ext(&name);
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        rows.push((
            active,
            mtime,
            DownloadStatusItem {
                name,
                size_bytes: meta.len(),
                active,
            },
        ));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    rows.into_iter().take(4).map(|(_, _, item)| item).collect()
}

pub fn scan_user_downloads() -> Vec<DownloadStatusItem> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return Vec::new();
    };
    scan_downloads_dir(&home.join("Downloads"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_active_browser_download_extensions() {
        assert!(is_active_download_ext("installer.exe.crdownload"));
        assert!(is_active_download_ext("archive.zip.part"));
        assert!(!is_active_download_ext("document.pdf"));
    }
}
