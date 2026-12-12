// [Diubah oleh Gemini - 2026-12-13] Kalender Libur Nasional ID, Parser .ics, Rak File (hapus satuan/multi-push), & Riwayat Clipboard Teks + File (CF_HDROP) Aman

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holiday {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub name: &'static str,
}

impl Holiday {
    pub fn date(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, self.day).unwrap_or(NaiveDate::MIN)
    }
}

/// Daftar Hari Libur Nasional Indonesia 2026–2027 (ringkas offline, 0 jaringan).
pub const INDONESIA_HOLIDAYS: &[Holiday] = &[
    Holiday { year: 2026, month: 1, day: 1, name: "Tahun Baru 2026" },
    Holiday { year: 2026, month: 1, day: 16, name: "Isra Miraj" },
    Holiday { year: 2026, month: 2, day: 17, name: "Tahun Baru Imlek" },
    Holiday { year: 2026, month: 3, day: 19, name: "Hari Suci Nyepi" },
    Holiday { year: 2026, month: 3, day: 21, name: "Idul Fitri 1447 H" },
    Holiday { year: 2026, month: 4, day: 3, name: "Wafat Yesus Kristus" },
    Holiday { year: 2026, month: 5, day: 1, name: "Hari Buruh Internasional" },
    Holiday { year: 2026, month: 5, day: 14, name: "Kenaikan Yesus Kristus" },
    Holiday { year: 2026, month: 5, day: 27, name: "Idul Adha 1447 H" },
    Holiday { year: 2026, month: 5, day: 31, name: "Hari Raya Waisak" },
    Holiday { year: 2026, month: 6, day: 1, name: "Hari Lahir Pancasila" },
    Holiday { year: 2026, month: 6, day: 16, name: "Tahun Baru Islam 1448 H" },
    Holiday { year: 2026, month: 8, day: 17, name: "HUT RI ke-81" },
    Holiday { year: 2026, month: 8, day: 25, name: "Maulid Nabi Muhammad" },
    Holiday { year: 2026, month: 12, day: 25, name: "Hari Raya Natal" },
    Holiday { year: 2027, month: 1, day: 1, name: "Tahun Baru 2027" },
    Holiday { year: 2027, month: 1, day: 5, name: "Isra Miraj" },
    Holiday { year: 2027, month: 2, day: 6, name: "Tahun Baru Imlek" },
    Holiday { year: 2027, month: 3, day: 9, name: "Hari Suci Nyepi" },
    Holiday { year: 2027, month: 3, day: 10, name: "Idul Fitri 1448 H" },
    Holiday { year: 2027, month: 5, day: 1, name: "Hari Buruh Internasional" },
    Holiday { year: 2027, month: 5, day: 17, name: "Idul Adha 1448 H" },
    Holiday { year: 2027, month: 6, day: 1, name: "Hari Lahir Pancasila" },
    Holiday { year: 2027, month: 8, day: 17, name: "HUT RI ke-82" },
    Holiday { year: 2027, month: 12, day: 25, name: "Hari Raya Natal" },
];

/// Mencari hari libur nasional terdekat >= `today` beserta selisih harinya.
pub fn next_holiday(today: NaiveDate) -> Option<(Holiday, i64)> {
    INDONESIA_HOLIDAYS
        .iter()
        .copied()
        .find(|h| h.date() >= today)
        .map(|h| (h, (h.date() - today).num_days()))
}

pub fn format_next_holiday(today: NaiveDate) -> String {
    match next_holiday(today) {
        Some((h, 0)) => format!("Hari ini: {}", h.name),
        Some((h, d)) => format!("{} ({} hari lagi)", h.name, d),
        None => "Tidak ada jadwal libur".to_string(),
    }
}

/// Satu berkas yang disimpan di Rak File (Drop Tray).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileShelf {
    pub items: Vec<ShelfEntry>,
}

impl FileShelf {
    pub const MAX_ITEMS: usize = 24;

    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("MacBookNotch").join("shelf.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_atomic(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let payload = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp, payload)?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(tmp, path)
    }

    pub fn push_path(&mut self, file_path: &Path) -> bool {
        let path_str = file_path.to_string_lossy().to_string();
        if path_str.is_empty() {
            return false;
        }
        let name = file_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path_str.clone());
        let size_bytes = fs::metadata(file_path).map(|m| m.len()).unwrap_or(0);
        self.items.retain(|i| !i.path.eq_ignore_ascii_case(&path_str));
        self.items.insert(
            0,
            ShelfEntry {
                name,
                path: path_str,
                size_bytes,
            },
        );
        self.items.truncate(Self::MAX_ITEMS);
        true
    }

    pub fn push_paths<P: AsRef<Path>>(&mut self, paths: &[P]) -> usize {
        let mut added = 0usize;
        for p in paths.iter().rev() {
            if self.push_path(p.as_ref()) {
                added += 1;
            }
        }
        added
    }

    pub fn remove(&mut self, idx: usize) -> Option<ShelfEntry> {
        if idx < self.items.len() {
            Some(self.items.remove(idx))
        } else {
            None
        }
    }

    pub fn all_paths(&self) -> Vec<PathBuf> {
        self.items.iter().map(|i| PathBuf::from(&i.path)).collect()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// Satu entri riwayat clipboard: dapat berupa teks polos atau daftar berkas (`CF_HDROP`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardItem {
    Text(String),
    Files(Vec<String>),
}

impl ClipboardItem {
    pub fn is_files(&self) -> bool {
        matches!(self, Self::Files(_))
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            Self::Files(_) => None,
        }
    }

    pub fn as_files(&self) -> Option<&[String]> {
        match self {
            Self::Files(v) => Some(v.as_slice()),
            Self::Text(_) => None,
        }
    }

    /// Ringkasan 1 baris yang bersih untuk tampilan UI (nama berkas / cuplikan teks).
    pub fn display_summary(&self) -> String {
        match self {
            Self::Text(s) => s
                .replace(['\r', '\n', '\t'], " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            Self::Files(paths) => {
                let first_name = paths
                    .first()
                    .and_then(|p| Path::new(p).file_name())
                    .and_then(|n| n.to_str())
                    .or_else(|| paths.first().map(String::as_str))
                    .unwrap_or("Berkas");
                if paths.len() <= 1 {
                    first_name.to_string()
                } else {
                    format!("{first_name} (+{})", paths.len() - 1)
                }
            }
        }
    }
}

/// Riwayat clipboard teks & berkas in-memory (tidak ditulis ke disk demi privasi).
#[derive(Debug, Clone, Default)]
pub struct ClipboardVault {
    pub entries: Vec<ClipboardItem>,
}

impl ClipboardVault {
    pub const MAX_ENTRIES: usize = 16;

    pub fn push(&mut self, text: String) -> bool {
        self.push_text(text)
    }

    pub fn push_text(&mut self, text: String) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.len() > 16_384 {
            return false;
        }
        let owned = trimmed.to_string();
        if self.entries.first().and_then(ClipboardItem::as_text) == Some(owned.as_str()) {
            return false;
        }
        self.entries.retain(|e| e.as_text() != Some(owned.as_str()));
        self.entries.insert(0, ClipboardItem::Text(owned));
        self.entries.truncate(Self::MAX_ENTRIES);
        true
    }

    pub fn push_files(&mut self, paths: Vec<String>) -> bool {
        let mut clean: Vec<String> = Vec::new();
        for p in paths {
            let t = p.trim();
            if !t.is_empty() && !clean.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                clean.push(t.to_string());
            }
        }
        if clean.is_empty() {
            return false;
        }
        let same_list = |a: &[String], b: &[String]| -> bool {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| x.eq_ignore_ascii_case(y))
        };
        if self
            .entries
            .first()
            .and_then(ClipboardItem::as_files)
            .is_some_and(|first| same_list(first, &clean))
        {
            return false;
        }
        self.entries
            .retain(|e| !e.as_files().is_some_and(|ex| same_list(ex, &clean)));
        self.entries.insert(0, ClipboardItem::Files(clean));
        self.entries.truncate(Self::MAX_ENTRIES);
        true
    }

    pub fn remove(&mut self, idx: usize) -> bool {
        if idx < self.entries.len() {
            self.entries.remove(idx);
            true
        } else {
            false
        }
    }

    pub fn first_text(&self) -> Option<&str> {
        self.entries.iter().find_map(ClipboardItem::as_text)
    }

    pub fn first_files(&self) -> Option<&[String]> {
        self.entries.iter().find_map(ClipboardItem::as_files)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

pub fn format_bytes_short(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

/// Satu acara kalender dari berkas `.ics` lokal (RFC 5545 `VEVENT`, 100% pure Rust).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub date: NaiveDate,
    pub time_hm: Option<String>,
    pub summary: String,
}

pub fn default_ics_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("MacBookNotch").join("calendar.ics")
}

/// Mem-parsing berkas iCalendar (`.ics`) menjadi daftar acara terurut tanggal.
pub fn parse_ics_events(raw: &str) -> Vec<CalendarEvent> {
    // Unfold line continuations sesuai RFC 5545 (CRLF + space/tab)
    let mut lines: Vec<String> = Vec::new();
    for line in raw.replace("\r\n", "\n").lines() {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(prev) = lines.last_mut() {
                prev.push_str(rest);
            }
        } else {
            lines.push(line.to_string());
        }
    }

    let mut out = Vec::new();
    let mut in_event = false;
    let mut cur_date: Option<NaiveDate> = None;
    let mut cur_time: Option<String> = None;
    let mut cur_summary: Option<String> = None;

    for line in lines {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            cur_date = None;
            cur_time = None;
            cur_summary = None;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_event {
                if let (Some(date), Some(summary)) = (cur_date.take(), cur_summary.take()) {
                    let clean = summary
                        .replace("\\,", ",")
                        .replace("\\;", ";")
                        .replace("\\n", " ")
                        .trim()
                        .to_string();
                    if !clean.is_empty() {
                        out.push(CalendarEvent {
                            date,
                            time_hm: cur_time.take(),
                            summary: clean,
                        });
                    }
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        if let Some((prop, val)) = trimmed.split_once(':') {
            let key = prop.split(';').next().unwrap_or("").trim();
            if key.eq_ignore_ascii_case("SUMMARY") {
                cur_summary = Some(val.trim().to_string());
            } else if key.eq_ignore_ascii_case("DTSTART") {
                let v = val.trim();
                if v.len() >= 8 {
                    let y = v[0..4].parse::<i32>().ok();
                    let m = v[4..6].parse::<u32>().ok();
                    let d = v[6..8].parse::<u32>().ok();
                    if let (Some(y), Some(m), Some(d)) = (y, m, d) {
                        cur_date = NaiveDate::from_ymd_opt(y, m, d);
                    }
                    if let Some(t_idx) = v.find('T') {
                        let ts = &v[t_idx + 1..];
                        if ts.len() >= 4
                            && ts[0..2].chars().all(|c| c.is_ascii_digit())
                            && ts[2..4].chars().all(|c| c.is_ascii_digit())
                        {
                            cur_time = Some(format!("{}:{}", &ts[0..2], &ts[2..4]));
                        }
                    }
                }
            }
        }
    }

    out.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.time_hm.cmp(&b.time_hm)));
    out
}

pub fn load_local_ics(path: &Path) -> Vec<CalendarEvent> {
    fs::read_to_string(path)
        .ok()
        .map(|raw| parse_ics_events(&raw))
        .unwrap_or_default()
}

pub fn upcoming_ics_events(
    events: &[CalendarEvent],
    today: NaiveDate,
    limit: usize,
) -> Vec<CalendarEvent> {
    events
        .iter()
        .filter(|e| e.date >= today)
        .take(limit)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_upcoming_indonesia_holiday_from_dec_8_2026() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let (h, days) = next_holiday(d).expect("Natal 2026 harus ditemukan");
        assert_eq!(h.name, "Hari Raya Natal");
        assert_eq!(days, 17);
    }

    #[test]
    fn shelf_dedupes_case_insensitively_and_caps_max_items() {
        let mut shelf = FileShelf::default();
        for i in 0..30 {
            let p = PathBuf::from(format!("C:\\tmp\\file_{i}.txt"));
            shelf.push_path(&p);
        }
        assert_eq!(shelf.items.len(), FileShelf::MAX_ITEMS);
        shelf.push_path(Path::new("c:\\tmp\\FILE_29.TXT"));
        assert_eq!(shelf.items.len(), FileShelf::MAX_ITEMS);
        assert_eq!(shelf.items[0].name, "FILE_29.TXT");
    }

    #[test]
    fn clipboard_vault_dedupes_and_ignores_blank() {
        let mut v = ClipboardVault::default();
        assert!(!v.push("   ".to_string()));
        assert!(v.push("Halo dunia".to_string()));
        assert!(!v.push("Halo dunia".to_string()));
        assert!(v.push("Item kedua".to_string()));
        assert_eq!(v.first_text(), Some("Item kedua"));
    }

    #[test]
    fn clipboard_vault_stores_files_and_text_with_item_removal() {
        let mut v = ClipboardVault::default();
        assert!(v.push_text("Catatan penting".to_string()));
        assert!(v.push_files(vec![
            "C:\\Docs\\laporan.pdf".to_string(),
            "C:\\Docs\\gambar.png".to_string(),
        ]));
        // Entri teratas adalah file, namun first_text() tetap mengembalikan teks terakhir
        assert_eq!(v.entries.len(), 2);
        assert!(v.entries[0].is_files());
        assert_eq!(v.first_text(), Some("Catatan penting"));
        assert_eq!(
            v.first_files(),
            Some(&["C:\\Docs\\laporan.pdf".to_string(), "C:\\Docs\\gambar.png".to_string()][..])
        );
        // Dedupe file case-insensitive
        assert!(!v.push_files(vec![
            "c:\\docs\\LAPORAN.PDF".to_string(),
            "c:\\docs\\GAMBAR.PNG".to_string(),
        ]));
        // Hapus satuan
        assert!(v.remove(0));
        assert_eq!(v.entries.len(), 1);
        assert!(!v.entries[0].is_files());
    }

    #[test]
    fn shelf_supports_single_item_removal() {
        let mut shelf = FileShelf::default();
        shelf.push_path(Path::new("C:\\tmp\\satu.pdf"));
        shelf.push_path(Path::new("C:\\tmp\\dua.png"));
        assert_eq!(shelf.items.len(), 2);
        let removed = shelf.remove(0).expect("harus bisa hapus item teratas");
        assert_eq!(removed.name, "dua.png");
        assert_eq!(shelf.items.len(), 1);
        assert_eq!(shelf.items[0].name, "satu.pdf");
    }

    #[test]
    fn parses_rfc5545_ics_events_and_filters_upcoming() {
        let sample = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261210T093000\r\nSUMMARY:Rapat Produk\\, Tim Inti\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261205\r\nSUMMARY:Acara Lewat\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let events = parse_ics_events(sample);
        assert_eq!(events.len(), 2);
        let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let up = upcoming_ics_events(&events, today, 5);
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].summary, "Rapat Produk, Tim Inti");
        assert_eq!(up[0].time_hm.as_deref(), Some("09:30"));
    }
}
