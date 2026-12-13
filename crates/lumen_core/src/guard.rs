// [Diubah oleh Gemini - 2026-12-11] Focus Guard 3-Tingkat + Anti-Porn 18+ (Global & Indonesia) + Blokir Kata Kunci Kustom (judul tab & query pencarian) + daftar terlihat 4-tab di Settings & Anti-PMO Streak 15 lencana (100% pure Rust)

use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MARK_START: &str = "# >>> Lumen Guard >>>";
pub const MARK_END: &str = "# <<< Lumen Guard <<<";
pub const MAX_BLOCKED_DOMAINS: usize = 5000;
pub const DEFAULT_HOSTS_PATH: &str = r"C:\Windows\System32\drivers\etc\hosts";
pub const HELPER_INSTALL_DIR: &str = r"C:\Program Files\Lumen Guard";
pub const HELPER_EXE_NAME: &str = "lumen-notch.exe";
pub const SCHEDULED_TASK_NAME: &str = "LumenGuard";

pub const DEFAULT_DELAY_MS: u64 = 10 * 60 * 1000;
pub const ACCESS_LOCK_DURATION_MS: u64 = 45_000;
pub const MS_PER_DAY: u64 = 86_400_000;

const RAW_DEFAULT_BLOCKLIST: &str = include_str!("../data/default_blocklist.txt");
const RAW_DEFAULT_KEYWORDS: &str = include_str!("../data/default_keywords.txt");
const RAW_QUOTES_JSON: &str = include_str!("../data/quotes.json");

pub const ACHIEVEMENTS: [&str; 15] = [
    "d1", "d3", "d7", "d14", "d21", "d30", "d60", "d90", "d180", "d365", "r1", "r10", "r50",
    "r100", "best",
];

const DAY_ACHIEVEMENTS: [(&str, u64); 10] = [
    ("d1", 1),
    ("d3", 3),
    ("d7", 7),
    ("d14", 14),
    ("d21", 21),
    ("d30", 30),
    ("d60", 60),
    ("d90", 90),
    ("d180", 180),
    ("d365", 365),
];

const RESIST_ACHIEVEMENTS: [(&str, u64); 4] = [("r1", 1), ("r10", 10), ("r50", 50), ("r100", 100)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrictMode {
    Warn,
    #[default]
    ForceClose,
    Lock,
}

impl StrictMode {
    pub fn rank(self) -> u8 {
        match self {
            Self::Warn => 0,
            Self::ForceClose => 1,
            Self::Lock => 2,
        }
    }

    pub fn label_id(self) -> &'static str {
        match self {
            Self::Warn => "Peringatan",
            Self::ForceClose => "Tutup Tab",
            Self::Lock => "Kunci 45d",
        }
    }

    pub fn next_cycle(self) -> Self {
        match self {
            Self::Warn => Self::ForceClose,
            Self::ForceClose => Self::Lock,
            Self::Lock => Self::Warn,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::ForceClose => "force_close",
            Self::Lock => "lock",
        }
    }

    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "warn" => Some(Self::Warn),
            "force_close" => Some(Self::ForceClose),
            "lock" => Some(Self::Lock),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlertKind {
    Site,
    Keyword,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardAlert {
    pub kind: AlertKind,
    pub app: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub at: u64,
    #[serde(default)]
    pub auto_closed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_until: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PendingOp {
    Disable,
    RemoveDomain,
    RemoveKeyword,
    DefaultOff,
    LowerStrictness,
    Uninstall,
}

impl PendingOp {
    pub fn label_id(self) -> &'static str {
        match self {
            Self::Disable => "Matikan blokir",
            Self::RemoveDomain => "Hapus situs",
            Self::RemoveKeyword => "Hapus kata kunci",
            Self::DefaultOff => "Matikan daftar bawaan",
            Self::LowerStrictness => "Turunkan tingkat ketat",
            Self::Uninstall => "Lepas helper hosts",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingChange {
    pub id: String,
    pub op: PendingOp,
    pub value: Option<String>,
    pub requested_at: u64,
    pub effective_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PersistedBlocker {
    pub enabled: bool,
    pub default_list: bool,
    pub strict_mode: StrictMode,
    pub domains: Vec<String>,
    pub keywords: Vec<String>,
    pub pending: Vec<PendingChange>,
    pub helper_installed: bool,
    pub hosts_applied: bool,
    pub uninstall_requested: bool,
}

impl Default for PersistedBlocker {
    fn default() -> Self {
        Self {
            enabled: true,
            default_list: true,
            strict_mode: StrictMode::ForceClose,
            domains: Vec::new(),
            keywords: Vec::new(),
            pending: Vec::new(),
            helper_installed: false,
            hosts_applied: false,
            uninstall_requested: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GuardDoc {
    pub schema_version: u32,
    pub start_at: u64,
    pub best_days: u64,
    pub prev_record_days: u64,
    pub best_celebrated_start_at: Option<u64>,
    pub resets: u64,
    pub last_reset_at: Option<u64>,
    pub achievements: BTreeMap<String, u64>,
    pub resisted_today: u64,
    pub resisted_date: String,
    pub resisted_total: u64,
    pub alerts_today: u64,
    pub alerts_date: String,
    pub blocker: PersistedBlocker,
}

impl Default for GuardDoc {
    fn default() -> Self {
        let now = now_ms();
        Self::new(now, "")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct RawQuote {
    id: String,
    kind: String,
    text: String,
    source: String,
    #[serde(default)]
    author: Option<String>,
}

/// Kutipan harian terkurasi (ayat Al-Qur'an tanpa teks Arab sesuai preferensi user + kutipan tokoh).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyQuote {
    pub id: String,
    pub kind: String,
    pub text: String,
    pub source: String,
    pub author: Option<String>,
}

pub fn curated_quotes() -> Vec<DailyQuote> {
    serde_json::from_str::<Vec<RawQuote>>(RAW_QUOTES_JSON)
        .unwrap_or_default()
        .into_iter()
        .map(|q| DailyQuote {
            id: q.id,
            kind: q.kind,
            text: q.text,
            source: q.source,
            author: q.author,
        })
        .collect()
}

pub fn pick_daily_quote(date: NaiveDate, offset: usize) -> DailyQuote {
    let list = curated_quotes();
    if list.is_empty() {
        return DailyQuote {
            id: "fallback".to_string(),
            kind: "tokoh".to_string(),
            text: "Disiplin kecil hari ini menjaga masa depan tetap bersih.".to_string(),
            source: "Lumen Notch".to_string(),
            author: None,
        };
    }
    let epoch = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap_or(NaiveDate::MIN);
    let days_since = (date - epoch).num_days().max(0) as usize;
    let idx = (days_since + offset) % list.len();
    list[idx].clone()
}

pub fn now_ms() -> u64 {
    Utc::now().timestamp_millis().max(0) as u64
}

pub fn blocker_delay_ms() -> u64 {
    if let Ok(raw) = std::env::var("MACBOOK_NOTCH_GUARD_DELAY_SEC") {
        if let Ok(sec) = raw.trim().parse::<u64>() {
            return sec.saturating_mul(1000);
        }
    }
    DEFAULT_DELAY_MS
}

pub fn default_guard_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Lumen").join("guard")
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Gagal buat direktori: {e}"))?;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = path.with_extension(format!("tmp.{}.{nanos}", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Gagal menulis file sementara: {e}"));
    }
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Gagal mengganti file secara atomik: {e}")
    })
}

pub fn default_domains() -> Vec<String> {
    let mut unique = BTreeSet::new();
    for raw in RAW_DEFAULT_BLOCKLIST.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Ok(valid) = validate_domain(trimmed) {
            unique.insert(valid);
        }
    }
    unique.into_iter().collect()
}

/// Jenis entri yang ditampilkan di daftar blokir Focus Guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuardEntryKind {
    Domain,
    Keyword,
}

/// Satu baris domain atau kata kunci terblokir untuk tampilan tabel & pencarian di Pengaturan → Fokus & Guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedDomainRow {
    pub domain: String,
    pub kind: GuardEntryKind,
    pub is_custom: bool,
    pub pending_remove: bool,
}

/// Validasi kata kunci kustom untuk pemblokiran judul tab & query pencarian browser.
/// Menggunakan normalisasi yang sama persis dengan mesin `match_keyword` (huruf kecil, spasi tunggal).
pub fn validate_keyword(raw: &str) -> Result<String, String> {
    let clean = normalize_for_keyword(raw);
    if clean.is_empty() {
        return Err("Kata kunci tidak boleh kosong".to_string());
    }
    let alnum_count = clean.chars().filter(|c| c.is_alphanumeric()).count();
    if alnum_count < 2 {
        return Err("Kata kunci minimal 2 huruf/angka".to_string());
    }
    if clean.chars().count() > 64 {
        return Err("Kata kunci maksimal 64 karakter".to_string());
    }
    Ok(clean)
}

pub fn default_keywords() -> Vec<String> {
    RAW_DEFAULT_KEYWORDS
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.to_ascii_lowercase())
        .collect()
}

/// Validasi domain ketat: hanya `[a-z0-9.-]`, menolak IP, spasi, komentar, dan host lokal.
pub fn validate_domain(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Domain tidak boleh kosong".to_string());
    }
    if trimmed.len() > 253 {
        return Err("Domain terlalu panjang".to_string());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return Err(format!("Karakter domain tidak valid: '{trimmed}'"));
    }
    let mut lower = trimmed.to_ascii_lowercase();
    if lower.starts_with('.') || lower.ends_with('.') || lower.contains("..") {
        return Err(format!("Format titik domain tidak valid: '{trimmed}'"));
    }
    if let Some(rest) = lower.strip_prefix("www.") {
        if rest.contains('.') {
            lower = rest.to_string();
        }
    }
    let labels: Vec<&str> = lower.split('.').collect();
    if labels.len() < 2 {
        return Err(format!("Domain minimal dua label: '{trimmed}'"));
    }
    for label in &labels {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return Err(format!("Label domain tidak valid: '{trimmed}'"));
        }
    }
    if labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit())) {
        return Err(format!("Alamat IP ditolak: '{trimmed}'"));
    }
    let tld = *labels.last().unwrap_or(&"");
    if tld.len() < 2 || tld.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("TLD tidak valid: '{trimmed}'"));
    }
    if matches!(
        lower.as_str(),
        "localhost" | "localhost.localdomain" | "local" | "broadcasthost" | "ip6-localhost"
    ) || matches!(tld, "localhost" | "local" | "localdomain" | "arpa")
    {
        return Err(format!("Host lokal tidak boleh diblokir: '{trimmed}'"));
    }
    Ok(lower)
}

pub fn normalize_unique_domains(domains: &[String]) -> Result<Vec<String>, String> {
    let mut unique = BTreeSet::new();
    for raw in domains {
        let valid = validate_domain(raw)?;
        unique.insert(valid);
        if unique.len() > MAX_BLOCKED_DOMAINS {
            return Err(format!("Maksimal {MAX_BLOCKED_DOMAINS} domain terblokir"));
        }
    }
    Ok(unique.into_iter().collect())
}

pub fn render_guard_section(domains: &[String], crlf: bool) -> Result<String, String> {
    let base = normalize_unique_domains(domains)?;
    let eol = if crlf { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(base.len() * 88 + 96);
    out.push_str(MARK_START);
    out.push_str(eol);
    let mut emitted = BTreeSet::new();
    for d in &base {
        for host in [d.as_str(), &format!("www.{d}")] {
            if emitted.insert(host.to_string()) {
                out.push_str("0.0.0.0 ");
                out.push_str(host);
                out.push_str(eol);
                out.push_str(":: ");
                out.push_str(host);
                out.push_str(eol);
            }
        }
    }
    out.push_str(MARK_END);
    out.push_str(eol);
    Ok(out)
}

pub fn replace_guard_section(existing: &str, domains: Option<&[String]>) -> Result<String, String> {
    let mut range = None;
    let mut start = None;
    let mut offset = 0;
    for line in existing.split_inclusive('\n') {
        match line.trim() {
            MARK_START if start.is_none() && range.is_none() => start = Some(offset),
            MARK_END if start.is_some() => {
                range = Some((start.take().unwrap(), offset + line.len()))
            }
            MARK_START | MARK_END => return Err("Penanda Guard ambigu".into()),
            _ => {}
        }
        offset += line.len();
    }
    if start.is_some() {
        return Err("Penanda Guard tidak berpasangan".into());
    }
    let (from, to) = range.unwrap_or((existing.len(), existing.len()));
    let mut out = existing[..from].to_owned();
    if let Some(list) = domains.filter(|v| !v.is_empty()) {
        let crlf = existing.contains("\r\n") || !existing.contains('\n');
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(if crlf { "\r\n" } else { "\n" });
        }
        out.push_str(&render_guard_section(list, crlf)?);
    }
    out.push_str(&existing[to..]);
    Ok(out)
}

fn parse_section_records(content: &str) -> (bool, BTreeSet<String>, BTreeSet<String>) {
    let mut in_section = false;
    let mut found = false;
    let mut v4 = BTreeSet::new();
    let mut v6 = BTreeSet::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line == MARK_START {
            in_section = true;
            found = true;
            continue;
        }
        if line == MARK_END {
            in_section = false;
            found = true;
            continue;
        }
        if !in_section || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let body = line.split('#').next().unwrap_or("").trim();
        let mut parts = body.split_whitespace();
        let Some(ip) = parts.next() else { continue };
        let Some(host) = parts.next() else { continue };
        let host_lower = host.to_ascii_lowercase();
        if ip == "0.0.0.0" {
            v4.insert(host_lower);
        } else if ip == "::" {
            v6.insert(host_lower);
        }
    }
    (found, v4, v6)
}

pub fn is_hosts_applied(content: &str, enabled: bool, domains: &[String]) -> bool {
    let (found, v4, v6) = parse_section_records(content);
    if !enabled || domains.is_empty() {
        return !found && v4.is_empty() && v6.is_empty();
    }
    let Ok(base) = normalize_unique_domains(domains) else {
        return false;
    };
    let mut expected = BTreeSet::new();
    for d in base {
        expected.insert(format!("www.{d}"));
        expected.insert(d);
    }
    found && v4 == expected && v6 == expected
}

pub fn apply_hosts_file_atomic(hosts_path: &Path, domains: Option<&[String]>) -> Result<usize, String> {
    let existing = match fs::read_to_string(hosts_path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Gagal membaca hosts: {e}")),
    };
    let normalized = match domains {
        Some(list) if !list.is_empty() => Some(normalize_unique_domains(list)?),
        _ => None,
    };
    let count = normalized.as_ref().map_or(0, Vec::len);
    let updated = replace_guard_section(&existing, normalized.as_deref())?;
    if let Some(parent) = hosts_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder hosts: {e}"))?;
        let bak = parent.join("hosts.lumen.bak");
        if hosts_path.is_file() && !bak.exists() {
            let _ = fs::write(&bak, existing.as_bytes());
        }
    }
    write_atomic(hosts_path, updated.as_bytes())?;
    Ok(count)
}

impl GuardDoc {
    pub fn new(now: u64, today: &str) -> Self {
        Self {
            schema_version: 1,
            start_at: now,
            best_days: 0,
            prev_record_days: 0,
            best_celebrated_start_at: None,
            resets: 0,
            last_reset_at: None,
            achievements: BTreeMap::new(),
            resisted_today: 0,
            resisted_date: today.to_string(),
            resisted_total: 0,
            alerts_today: 0,
            alerts_date: today.to_string(),
            blocker: PersistedBlocker::default(),
        }
    }

    pub fn default_path() -> PathBuf {
        default_guard_dir().join("guard.json")
    }

    pub fn load_or_default(path: &Path, now: u64, today: &str) -> Self {
        let mut doc = fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_else(|| Self::new(now, today));
        if doc.start_at == 0 || doc.start_at > now {
            doc.start_at = now;
        }
        doc.sync_time(now, today);
        doc
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(path, &bytes)
    }

    pub fn current_days(&self, now: u64) -> u64 {
        now.saturating_sub(self.start_at) / MS_PER_DAY
    }

    pub fn effective_domains(&self) -> Vec<String> {
        if !self.blocker.enabled {
            return Vec::new();
        }
        let mut set = BTreeSet::new();
        if self.blocker.default_list {
            for d in default_domains() {
                set.insert(d);
            }
        }
        for d in &self.blocker.domains {
            if let Ok(valid) = validate_domain(d) {
                set.insert(valid);
            }
        }
        set.into_iter().collect()
    }

    pub fn effective_domain_set(&self) -> HashSet<String> {
        self.effective_domains().into_iter().collect()
    }

    pub fn effective_keywords(&self) -> Vec<String> {
        if !self.blocker.enabled {
            return Vec::new();
        }
        let mut out = if self.blocker.default_list {
            default_keywords()
        } else {
            Vec::new()
        };
        for kw in &self.blocker.keywords {
            if let Ok(clean) = validate_keyword(kw) {
                if !out.contains(&clean) {
                    out.push(clean);
                }
            }
        }
        out
    }

    pub fn unlocked_count(&self) -> usize {
        ACHIEVEMENTS
            .iter()
            .filter(|id| self.achievements.contains_key(**id))
            .count()
    }

    pub fn plant_stage(&self, now: u64) -> &'static str {
        match self.current_days(now) {
            0..=2 => "Benih Baru",
            3..=6 => "Tunas Muda",
            7..=14 => "Daun Rimbun",
            15..=29 => "Pohon Kuat",
            _ => "Pohon Berbuah",
        }
    }

    pub fn add_domain(&mut self, raw: &str) -> Result<String, String> {
        let clean = validate_domain(raw)?;
        self.blocker
            .pending
            .retain(|p| !(p.op == PendingOp::RemoveDomain && p.value.as_deref() == Some(&clean)));
        if !self.blocker.domains.contains(&clean) {
            self.blocker.domains.push(clean.clone());
            self.blocker.domains.sort();
        }
        Ok(clean)
    }

    pub fn request_remove_domain(&mut self, domain: &str, now: u64, delay_ms: u64) -> bool {
        let Ok(clean) = validate_domain(domain) else {
            return false;
        };
        if !self.blocker.domains.contains(&clean) {
            return false;
        }
        self.enqueue_pending(PendingOp::RemoveDomain, Some(clean), now, delay_ms)
    }

    pub fn add_keyword(&mut self, raw: &str) -> Result<String, String> {
        let clean = validate_keyword(raw)?;
        self.blocker
            .pending
            .retain(|p| !(p.op == PendingOp::RemoveKeyword && p.value.as_deref() == Some(&clean)));
        if !self.blocker.keywords.contains(&clean) {
            self.blocker.keywords.push(clean.clone());
            self.blocker.keywords.sort();
        }
        Ok(clean)
    }

    pub fn request_remove_keyword(&mut self, keyword: &str, now: u64, delay_ms: u64) -> bool {
        let Ok(clean) = validate_keyword(keyword) else {
            return false;
        };
        if !self.blocker.keywords.contains(&clean) {
            return false;
        }
        self.enqueue_pending(PendingOp::RemoveKeyword, Some(clean), now, delay_ms)
    }

    pub fn set_enabled(&mut self, enable: bool, now: u64, delay_ms: u64) -> bool {
        if enable {
            self.blocker.pending.retain(|p| p.op != PendingOp::Disable);
            let changed = !self.blocker.enabled;
            self.blocker.enabled = true;
            changed
        } else if self.blocker.enabled {
            self.enqueue_pending(PendingOp::Disable, None, now, delay_ms)
        } else {
            false
        }
    }

    /// Mengaktifkan/mematikan daftar Anti-Porn 18+ (Global & Indonesia).
    /// Menyalakan langsung aktif; mematikan wajib lewat jeda pending 10 menit anti-impulsif.
    pub fn set_default_list(&mut self, enable: bool, now: u64, delay_ms: u64) -> bool {
        if enable {
            self.blocker.pending.retain(|p| p.op != PendingOp::DefaultOff);
            let changed = !self.blocker.default_list;
            self.blocker.default_list = true;
            changed
        } else if self.blocker.default_list {
            self.enqueue_pending(PendingOp::DefaultOff, None, now, delay_ms)
        } else {
            false
        }
    }

    /// Mengembalikan daftar domain & kata kunci terblokir tersaring untuk ditampilkan di Pengaturan → Fokus & Guard.
    /// `filter_tab`: `0` = Domain Kustom, `1` = Kata Kunci (Kustom + Anti-Porn 18+), `2` = Anti-Porn 18+ (Domain), `3` = Semua.
    pub fn list_blocked_domains(&self, filter_tab: usize, query: &str) -> Vec<BlockedDomainRow> {
        let q = query.trim().to_ascii_lowercase();
        let pending_domain_removals: HashSet<&str> = self
            .blocker
            .pending
            .iter()
            .filter(|p| p.op == PendingOp::RemoveDomain)
            .filter_map(|p| p.value.as_deref())
            .collect();
        let pending_kw_removals: HashSet<&str> = self
            .blocker
            .pending
            .iter()
            .filter(|p| p.op == PendingOp::RemoveKeyword)
            .filter_map(|p| p.value.as_deref())
            .collect();
        let custom_domain_set: HashSet<&str> =
            self.blocker.domains.iter().map(String::as_str).collect();
        let custom_kw_set: HashSet<&str> =
            self.blocker.keywords.iter().map(String::as_str).collect();
        let mut out = Vec::new();

        if filter_tab == 0 || filter_tab == 3 {
            for d in &self.blocker.domains {
                if q.is_empty() || d.contains(&q) {
                    out.push(BlockedDomainRow {
                        domain: d.clone(),
                        kind: GuardEntryKind::Domain,
                        is_custom: true,
                        pending_remove: pending_domain_removals.contains(d.as_str()),
                    });
                }
            }
        }
        if filter_tab == 1 || filter_tab == 3 {
            for kw in &self.blocker.keywords {
                if q.is_empty() || kw.contains(&q) {
                    out.push(BlockedDomainRow {
                        domain: kw.clone(),
                        kind: GuardEntryKind::Keyword,
                        is_custom: true,
                        pending_remove: pending_kw_removals.contains(kw.as_str()),
                    });
                }
            }
        }
        if filter_tab == 2 || filter_tab == 3 {
            for d in default_domains() {
                if filter_tab == 3 && custom_domain_set.contains(d.as_str()) {
                    continue;
                }
                if q.is_empty() || d.contains(&q) {
                    out.push(BlockedDomainRow {
                        domain: d,
                        kind: GuardEntryKind::Domain,
                        is_custom: false,
                        pending_remove: false,
                    });
                }
            }
        }
        if filter_tab == 1 || filter_tab == 3 {
            for kw in default_keywords() {
                if custom_kw_set.contains(kw.as_str()) {
                    continue;
                }
                if q.is_empty() || kw.contains(&q) {
                    out.push(BlockedDomainRow {
                        domain: kw,
                        kind: GuardEntryKind::Keyword,
                        is_custom: false,
                        pending_remove: false,
                    });
                }
            }
        }
        out
    }

    /// Menaikkan level langsung berlaku & membatalkan pending penurunan; menurunkan masuk cooldown 10 menit.
    pub fn set_strict_mode(&mut self, target: StrictMode, now: u64, delay_ms: u64) -> bool {
        if target == self.blocker.strict_mode {
            self.blocker
                .pending
                .retain(|p| p.op != PendingOp::LowerStrictness);
            return false;
        }
        if target.rank() > self.blocker.strict_mode.rank() {
            self.blocker
                .pending
                .retain(|p| p.op != PendingOp::LowerStrictness);
            self.blocker.strict_mode = target;
            true
        } else {
            self.blocker
                .pending
                .retain(|p| p.op != PendingOp::LowerStrictness);
            self.enqueue_pending(
                PendingOp::LowerStrictness,
                Some(target.as_str().to_string()),
                now,
                delay_ms,
            )
        }
    }

    pub fn cancel_pending(&mut self, id: &str) -> bool {
        let before = self.blocker.pending.len();
        self.blocker.pending.retain(|p| p.id != id);
        self.blocker.pending.len() != before
    }

    pub fn cancel_all_pending(&mut self) -> bool {
        if self.blocker.pending.is_empty() {
            return false;
        }
        self.blocker.pending.clear();
        true
    }

    fn enqueue_pending(
        &mut self,
        op: PendingOp,
        value: Option<String>,
        now: u64,
        delay_ms: u64,
    ) -> bool {
        if self
            .blocker
            .pending
            .iter()
            .any(|p| p.op == op && p.value == value)
        {
            return false;
        }
        let id = format!("p-{}-{}", now, self.blocker.pending.len() + 1);
        self.blocker.pending.push(PendingChange {
            id,
            op,
            value,
            requested_at: now,
            effective_at: now.saturating_add(delay_ms),
        });
        true
    }

    pub fn record_resisted(&mut self, now: u64, today: &str) {
        if self.resisted_date != today {
            self.resisted_today = 0;
            self.resisted_date = today.to_string();
        }
        self.resisted_today = self.resisted_today.saturating_add(1);
        self.resisted_total = self.resisted_total.saturating_add(1);
        self.evaluate_achievements(now);
    }

    pub fn record_alert(&mut self, today: &str) {
        if self.alerts_date != today {
            self.alerts_today = 0;
            self.alerts_date = today.to_string();
        }
        self.alerts_today = self.alerts_today.saturating_add(1);
    }

    pub fn record_relapse(&mut self, now: u64) {
        let cur = self.current_days(now);
        self.best_days = self.best_days.max(cur);
        self.prev_record_days = self.best_days;
        self.resets = self.resets.saturating_add(1);
        self.last_reset_at = Some(now);
        self.start_at = now;
    }

    /// Sinkronkan pergantian hari, pencapaian, serta eksekusi perubahan pending yang sudah jatuh tempo.
    /// Mengembalikan `true` jika state atau daftar blokir berubah.
    pub fn sync_time(&mut self, now: u64, today: &str) -> bool {
        let mut changed = false;
        if !today.is_empty() && self.resisted_date != today {
            self.resisted_today = 0;
            self.resisted_date = today.to_string();
            changed = true;
        }
        if !today.is_empty() && self.alerts_date != today {
            self.alerts_today = 0;
            self.alerts_date = today.to_string();
            changed = true;
        }
        let (due, remaining): (Vec<_>, Vec<_>) = self
            .blocker
            .pending
            .drain(..)
            .partition(|p| p.effective_at <= now);
        self.blocker.pending = remaining;
        for item in due {
            changed = true;
            match item.op {
                PendingOp::Disable => self.blocker.enabled = false,
                PendingOp::DefaultOff => self.blocker.default_list = false,
                PendingOp::RemoveDomain => {
                    if let Some(d) = item.value {
                        self.blocker.domains.retain(|x| x != &d);
                    }
                }
                PendingOp::RemoveKeyword => {
                    if let Some(k) = item.value {
                        self.blocker.keywords.retain(|x| x != &k);
                    }
                }
                PendingOp::LowerStrictness => {
                    if let Some(m) = item.value.as_deref().and_then(StrictMode::parse_str) {
                        self.blocker.strict_mode = m;
                    }
                }
                PendingOp::Uninstall => {
                    self.blocker.uninstall_requested = true;
                    self.blocker.enabled = false;
                }
            }
        }
        if self.evaluate_achievements(now) {
            changed = true;
        }
        changed
    }

    fn evaluate_achievements(&mut self, now: u64) -> bool {
        let mut changed = false;
        let days = self.current_days(now);
        for (id, threshold) in DAY_ACHIEVEMENTS {
            if days >= threshold && !self.achievements.contains_key(id) {
                self.achievements.insert(id.to_string(), now);
                changed = true;
            }
        }
        for (id, threshold) in RESIST_ACHIEVEMENTS {
            if self.resisted_total >= threshold && !self.achievements.contains_key(id) {
                self.achievements.insert(id.to_string(), now);
                changed = true;
            }
        }
        if self.prev_record_days > 0
            && days > self.prev_record_days
            && self.best_celebrated_start_at != Some(self.start_at)
        {
            self.best_celebrated_start_at = Some(self.start_at);
            self.achievements.insert("best".to_string(), now);
            changed = true;
        }
        if days > self.best_days {
            self.best_days = days;
            changed = true;
        }
        changed
    }
}

// ---------- Deteksi Pelanggaran Browser (100% Pure Rust, 0 crate URL/ICU bloat) ----------

pub fn is_browser_exe(exe: &str) -> bool {
    [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "opera.exe",
        "brave.exe",
        "vivaldi.exe",
        "chromium.exe",
        "zen.exe",
        "arc.exe",
        "thorium.exe",
        "floorp.exe",
        "waterfox.exe",
        "librewolf.exe",
    ]
    .iter()
    .any(|name| exe.eq_ignore_ascii_case(name))
}

pub fn percent_decode_lossy(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn fold_basic_accent(ch: char) -> char {
    match ch {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

pub fn normalize_for_keyword(input: &str) -> String {
    let decoded = percent_decode_lossy(input);
    let mut out = String::with_capacity(decoded.len());
    for raw_ch in decoded.chars().flat_map(char::to_lowercase) {
        let ch = fold_basic_accent(raw_ch);
        if ch.is_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim_end().to_owned()
}

pub fn extract_domain_from_bar(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return None;
    }
    let rest = if let Some((scheme, after)) = trimmed.split_once("://") {
        if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
            return None;
        }
        after
    } else if trimmed.contains(':') && !trimmed.contains('.') {
        return None;
    } else {
        trimmed
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = host_port.split(':').next()?;
    validate_domain(host).ok()
}

pub fn extract_domain_from_title(exe: &str, title: &str) -> Option<String> {
    if !is_browser_exe(exe) {
        return None;
    }
    for part in title.rsplit(" - ").map(str::trim) {
        if part.eq_ignore_ascii_case("youtube") {
            return Some("youtube.com".into());
        }
        if let Ok(domain) = validate_domain(part) {
            return Some(domain);
        }
    }
    None
}

pub fn match_domain(domain: &str, blocked: &HashSet<String>) -> Option<String> {
    let mut suffix = domain;
    loop {
        if blocked.contains(suffix) {
            return Some(suffix.to_owned());
        }
        suffix = suffix.split_once('.')?.1;
    }
}

pub fn match_domain_in_text(text: &str, blocked: &HashSet<String>) -> Option<String> {
    if blocked.is_empty() || text.trim().is_empty() {
        return None;
    }
    let once = percent_decode_lossy(text);
    let decoded = percent_decode_lossy(&once);
    for raw_token in
        decoded.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
    {
        let token = raw_token.trim_matches(|c| c == '.' || c == '-');
        if token.len() < 4 || !token.contains('.') {
            continue;
        }
        if let Ok(domain) = validate_domain(token) {
            if let Some(matched) = match_domain(&domain, blocked) {
                return Some(matched);
            }
        }
    }
    None
}

pub fn is_committed_bar_url(bar: &str) -> bool {
    let lower = bar.trim().to_ascii_lowercase();
    lower.contains("://")
        || lower.contains("?q=")
        || lower.contains("&q=")
        || lower.contains("?p=")
        || lower.contains("&p=")
        || lower.contains("search_query=")
        || lower.contains("/search?")
        || lower.contains("/search/")
}

pub fn match_keyword(text: &str, keywords: &[String]) -> Option<String> {
    let haystack = format!(" {} ", normalize_for_keyword(text));
    keywords
        .iter()
        .find(|key| {
            let word = normalize_for_keyword(key);
            !word.is_empty() && haystack.contains(&format!(" {word} "))
        })
        .cloned()
}

pub fn detect_violation(
    exe: &str,
    title: &str,
    bar: Option<&str>,
    bar_focused: bool,
    blocked: &HashSet<String>,
    keywords: &[String],
) -> Option<(AlertKind, String)> {
    let committed_bar = bar.filter(|text| !bar_focused || is_committed_bar_url(text));
    let direct_domain = committed_bar
        .and_then(extract_domain_from_bar)
        .or_else(|| extract_domain_from_title(exe, title));
    if let Some(matched) = direct_domain
        .as_deref()
        .and_then(|d| match_domain(d, blocked))
    {
        return Some((AlertKind::Site, matched));
    }
    if let Some(matched) = committed_bar
        .and_then(|s| match_domain_in_text(s, blocked))
        .or_else(|| match_domain_in_text(title, blocked))
    {
        return Some((AlertKind::Site, matched));
    }
    if let Some(matched) = match_keyword(title, keywords)
        .or_else(|| committed_bar.and_then(|s| match_keyword(s, keywords)))
    {
        return Some((AlertKind::Keyword, matched));
    }
    None
}

pub fn mask_match(kind: AlertKind, matched: &str) -> String {
    let (label, suffix) = if kind == AlertKind::Site {
        matched.rsplit_once('.').unwrap_or((matched, ""))
    } else {
        (matched, "")
    };
    let prefix: String = label
        .chars()
        .take(if label.chars().count() > 2 { 2 } else { 1 })
        .collect();
    if suffix.is_empty() {
        format!("{prefix}***")
    } else {
        format!("{prefix}***.{suffix}")
    }
}

pub struct StrictCloseGate {
    cooldown_ms: u64,
    last_close: HashMap<isize, u64>,
}

impl StrictCloseGate {
    pub fn new(cooldown_ms: u64) -> Self {
        Self {
            cooldown_ms,
            last_close: HashMap::new(),
        }
    }

    pub fn can_close(&self, hwnd: isize, now: u64) -> bool {
        match self.last_close.get(&hwnd) {
            Some(&at) => now.saturating_sub(at) >= self.cooldown_ms,
            None => true,
        }
    }

    pub fn record_close(&mut self, hwnd: isize, now: u64) {
        let prune = self.cooldown_ms.saturating_mul(4);
        self.last_close
            .retain(|_, at| now.saturating_sub(*at) < prune);
        self.last_close.insert(hwnd, now);
    }
}

#[derive(Debug, Default)]
pub struct BrowserLockGate {
    until_ms: Option<u64>,
}

impl BrowserLockGate {
    pub fn engage(&mut self, now: u64, duration_ms: u64) -> u64 {
        let next = now.saturating_add(duration_ms);
        let eff = self.until_ms.map_or(next, |cur| cur.max(next));
        self.until_ms = Some(eff);
        eff
    }

    pub fn is_locked(&self, now: u64) -> bool {
        self.until_ms.is_some_and(|u| now < u)
    }

    pub fn remaining_ms(&self, now: u64) -> u64 {
        self.until_ms.map(|u| u.saturating_sub(now)).unwrap_or(0)
    }
}

pub struct AlertDebouncer {
    window_ms: u64,
    last: HashMap<(AlertKind, String), u64>,
}

impl AlertDebouncer {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window_ms,
            last: HashMap::new(),
        }
    }

    pub fn should_emit(&mut self, kind: AlertKind, key: &str, now: u64) -> bool {
        self.last
            .retain(|_, at| now.saturating_sub(*at) < self.window_ms);
        if let std::collections::hash_map::Entry::Vacant(slot) =
            self.last.entry((kind, key.to_owned()))
        {
            slot.insert(now);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_domains_and_renders_idempotent_hosts_section() {
        assert_eq!(validate_domain("WWW.Example.COM").unwrap(), "example.com");
        assert!(validate_domain("127.0.0.1").is_err());
        assert!(validate_domain("localhost").is_err());
        assert!(validate_domain("bad domain.com").is_err());

        let base = "# existing\r\n127.0.0.1 localhost\r\n";
        let domains = vec!["example.com".to_string()];
        let updated = replace_guard_section(base, Some(&domains)).unwrap();
        assert!(updated.contains("0.0.0.0 example.com"));
        assert!(updated.contains(":: www.example.com"));
        assert!(is_hosts_applied(&updated, true, &domains));

        let removed = replace_guard_section(&updated, None).unwrap();
        assert!(is_hosts_applied(&removed, false, &[]));
        assert!(removed.contains("127.0.0.1 localhost"));
    }

    #[test]
    fn strict_mode_raise_is_immediate_and_lower_waits_10_minutes() {
        let mut doc = GuardDoc::new(1_000, "2026-12-09");
        doc.blocker.strict_mode = StrictMode::Warn;

        // Naik langsung berlaku
        assert!(doc.set_strict_mode(StrictMode::Lock, 2_000, DEFAULT_DELAY_MS));
        assert_eq!(doc.blocker.strict_mode, StrictMode::Lock);
        assert!(doc.blocker.pending.is_empty());

        // Turun masuk pending 10 menit
        assert!(doc.set_strict_mode(StrictMode::Warn, 3_000, DEFAULT_DELAY_MS));
        assert_eq!(doc.blocker.strict_mode, StrictMode::Lock);
        assert_eq!(doc.blocker.pending.len(), 1);

        // Sebelum 10 menit belum berubah
        doc.sync_time(3_000 + DEFAULT_DELAY_MS - 1, "2026-12-09");
        assert_eq!(doc.blocker.strict_mode, StrictMode::Lock);

        // Setelah 10 menit berlaku otomatis
        doc.sync_time(3_000 + DEFAULT_DELAY_MS, "2026-12-09");
        assert_eq!(doc.blocker.strict_mode, StrictMode::Warn);
        assert!(doc.blocker.pending.is_empty());
    }

    #[test]
    fn detects_blocked_domain_in_search_query_and_respects_word_boundaries() {
        let blocked: HashSet<String> = ["badsite.org".to_string()].into_iter().collect();
        let keywords = vec!["porn".to_string(), "bokep".to_string()];

        assert_eq!(
            detect_violation(
                "chrome.exe",
                "badsite.org - Google Search",
                Some("https://www.google.com/search?q=badsite.org"),
                false,
                &blocked,
                &keywords
            ),
            Some((AlertKind::Site, "badsite.org".to_string()))
        );
        assert_eq!(
            detect_violation(
                "msedge.exe",
                "Edukasi anti pornografi remaja",
                Some("https://kemdikbud.go.id/artikel"),
                false,
                &blocked,
                &keywords
            ),
            None
        );
        assert_eq!(mask_match(AlertKind::Site, "badsite.org"), "ba***.org");
    }

    #[test]
    fn curated_blocklist_and_quotes_load_non_empty_without_arabic_required() {
        let doms = default_domains();
        assert!(doms.len() >= 600, "expected global + ID adult list >= 600, got {}", doms.len());
        assert!(doms.contains(&"pornhub.com".to_string()));
        assert!(doms.contains(&"missav.com".to_string()));
        assert!(doms.contains(&"simontok.com".to_string()));
        assert!(doms.contains(&"nekopoi.care".to_string()));
        assert!(doms.contains(&"bokepindo.pro".to_string()));
        let kws = default_keywords();
        assert!(kws.contains(&"simontok".to_string()));
        assert!(kws.contains(&"bokep indo".to_string()));
        let q = pick_daily_quote(NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(), 0);
        assert!(!q.text.is_empty());
        assert!(!q.source.is_empty());
    }

    #[test]
    fn anti_porn_toggle_and_blocked_domain_list_filtering_work() {
        let mut doc = GuardDoc::new(10_000, "2026-12-10");
        doc.add_domain("tiktok.com").unwrap();
        doc.add_domain("twitter.com").unwrap();

        let custom_rows = doc.list_blocked_domains(0, "");
        assert_eq!(custom_rows.len(), 2);
        assert!(custom_rows
            .iter()
            .all(|r| r.is_custom && r.kind == GuardEntryKind::Domain));

        let porn_rows = doc.list_blocked_domains(2, "simontok");
        assert!(!porn_rows.is_empty());
        assert!(porn_rows.iter().all(|r| !r.is_custom
            && r.kind == GuardEntryKind::Domain
            && r.domain.contains("simontok")));

        let all_rows = doc.list_blocked_domains(3, "");
        assert_eq!(all_rows[0].domain, "tiktok.com");
        assert!(all_rows.len() > 600);

        // Mematikan Anti-Porn 18+ masuk cooldown 10 menit
        assert!(doc.set_default_list(false, 20_000, DEFAULT_DELAY_MS));
        assert!(doc.blocker.default_list);
        assert_eq!(doc.blocker.pending.len(), 1);
        assert_eq!(doc.blocker.pending[0].op, PendingOp::DefaultOff);

        // Menyalakan kembali membatalkan pending
        doc.set_default_list(true, 21_000, DEFAULT_DELAY_MS);
        assert!(doc.blocker.pending.is_empty());
        assert!(doc.blocker.default_list);
    }

    #[test]
    fn custom_keyword_blocker_validates_enforces_cooldown_lists_and_detects_browser_violations() {
        // 1. Validasi kata kunci kustom
        assert_eq!(validate_keyword("  Slot   Gacor! ").unwrap(), "slot gacor");
        assert_eq!(validate_keyword("JUDOL").unwrap(), "judol");
        assert!(validate_keyword("").is_err());
        assert!(validate_keyword("a").is_err());
        assert!(validate_keyword("   !!!  ").is_err());

        // 2. Tambah kata kunci kustom -> langsung masuk effective_keywords & tab Kata Kunci (1)
        let mut doc = GuardDoc::new(10_000, "2026-12-11");
        assert_eq!(doc.add_keyword("Slot Gacor").unwrap(), "slot gacor");
        assert_eq!(doc.add_keyword("judol").unwrap(), "judol");
        assert_eq!(doc.blocker.keywords, vec!["judol".to_string(), "slot gacor".to_string()]);

        let kws = doc.effective_keywords();
        assert!(kws.contains(&"judol".to_string()));
        assert!(kws.contains(&"slot gacor".to_string()));

        // Tab 1 (Kata Kunci) menampilkan kata kunci kustom di paling atas lalu bawaan Anti-Porn
        let kw_rows = doc.list_blocked_domains(1, "");
        assert_eq!(kw_rows[0].domain, "judol");
        assert_eq!(kw_rows[0].kind, GuardEntryKind::Keyword);
        assert!(kw_rows[0].is_custom);
        assert_eq!(kw_rows[1].domain, "slot gacor");
        assert_eq!(kw_rows[1].kind, GuardEntryKind::Keyword);
        assert!(kw_rows[1].is_custom);
        assert!(kw_rows.iter().any(|r| !r.is_custom && r.kind == GuardEntryKind::Keyword));

        // 3. Deteksi pelanggaran browser menangkap kata kunci kustom di judul & query pencarian
        let blocked = doc.effective_domain_set();
        assert_eq!(
            detect_violation(
                "opera.exe",
                "Promo Slot Gacor Hari Ini - Opera",
                Some("https://example-news.id/promo"),
                false,
                &blocked,
                &kws
            ),
            Some((AlertKind::Keyword, "slot gacor".to_string()))
        );
        assert_eq!(
            detect_violation(
                "chrome.exe",
                "Google Search",
                Some("https://www.google.com/search?q=situs+judol+terpercaya"),
                false,
                &blocked,
                &kws
            ),
            Some((AlertKind::Keyword, "judol".to_string()))
        );

        // 4. Hapus kata kunci kustom wajib cooldown 10 menit (anti-impulsif), bisa dibatalkan saat ditambah lagi
        assert!(doc.request_remove_keyword("judol", 20_000, DEFAULT_DELAY_MS));
        assert!(doc.blocker.keywords.contains(&"judol".to_string()));
        let after_req = doc.list_blocked_domains(1, "judol");
        assert_eq!(after_req.len(), 1);
        assert!(after_req[0].pending_remove);

        // Sebelum 10 menit belum terhapus
        doc.sync_time(20_000 + DEFAULT_DELAY_MS - 1, "2026-12-11");
        assert!(doc.blocker.keywords.contains(&"judol".to_string()));

        // Tepat 10 menit terhapus otomatis
        doc.sync_time(20_000 + DEFAULT_DELAY_MS, "2026-12-11");
        assert!(!doc.blocker.keywords.contains(&"judol".to_string()));
    }
}
