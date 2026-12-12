// [Diubah oleh Gemini - 2026-12-12] Klien WinHTTP HTTPS + Mesin Lirik LRCLIB Cerdas (pembersih judul YouTube/browser, multi-timestamp LRC + offset, scoring durasi, & cache lokal instan)

use notch_core::guard::write_atomic;
use notch_core::navigation::LyricLine;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
    WINHTTP_FLAG_SECURE,
};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

/// Permintaan HTTPS GET/POST aman via WinHTTP (port 443 wajib TLS, validasi sertifikat tetap aktif).
pub fn https_request(
    host: &str,
    path: &str,
    method: &str,
    extra_headers: &str,
    body: Option<&[u8]>,
) -> Result<String, String> {
    unsafe {
        let session = WinHttpOpen(
            w!("MacBookNotch/2.1"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen gagal".to_string());
        }
        let _ = WinHttpSetTimeouts(session, 5_000, 6_000, 6_000, 8_000);

        let host_h = HSTRING::from(host);
        let connect = WinHttpConnect(session, PCWSTR(host_h.as_ptr()), 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect gagal".to_string());
        }

        let method_h = HSTRING::from(method);
        let path_h = HSTRING::from(path);
        let request = WinHttpOpenRequest(
            connect,
            PCWSTR(method_h.as_ptr()),
            PCWSTR(path_h.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest gagal".to_string());
        }

        if !extra_headers.is_empty() {
            let hdr_u16: Vec<u16> = extra_headers.encode_utf16().collect();
            let _ = WinHttpAddRequestHeaders(request, &hdr_u16, WINHTTP_ADDREQ_FLAG_ADD);
        }

        let (ptr, len) = match body {
            Some(b) if !b.is_empty() => (Some(b.as_ptr().cast()), b.len() as u32),
            _ => (None, 0),
        };
        let send_ok = WinHttpSendRequest(request, None, ptr, len, len, 0).is_ok();
        let recv_ok = send_ok && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();

        let mut out = Vec::new();
        if recv_ok {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                if out.len() > 2 * 1024 * 1024 {
                    break;
                }
                let mut buf = vec![0u8; avail.min(16_384) as usize];
                let mut read = 0u32;
                if WinHttpReadData(request, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read)
                    .is_err()
                    || read == 0
                {
                    break;
                }
                out.extend_from_slice(&buf[..read as usize]);
            }
        }

        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);

        if !recv_ok {
            return Err("Permintaan HTTPS gagal atau timeout".to_string());
        }
        String::from_utf8(out).map_err(|e| format!("Respons bukan UTF-8: {e}"))
    }
}

pub fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Cuaca live dari Open-Meteo (tanpa API key).
pub fn fetch_weather_open_meteo(lat: f64, lon: f64) -> Result<(i16, String), String> {
    let path = format!(
        "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,weather_code&timezone=auto"
    );
    let raw = https_request("api.open-meteo.com", &path, "GET", "", None)?;
    let val: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let cur = val.get("current").ok_or("current cuaca kosong")?;
    let temp = cur
        .get("temperature_2m")
        .and_then(|v| v.as_f64())
        .ok_or("suhu kosong")?
        .round() as i16;
    let code = cur.get("weather_code").and_then(|v| v.as_u64()).unwrap_or(0);
    Ok((temp, wmo_code_id(code).to_string()))
}

pub fn wmo_code_id(code: u64) -> &'static str {
    match code {
        0 => "Cerah",
        1 | 2 => "Cerah Berawan",
        3 => "Berawan",
        45 | 48 => "Berkabut",
        51..=57 => "Gerimis",
        61..=67 | 80..=82 => "Hujan",
        95..=99 => "Badai Petir",
        _ => "Berawan",
    }
}

/// Parsing lirik LRC format `[mm:ss.xx]`, `[mm:ss,xx]`, multi-timestamp `[00:12.30][01:05.40] teks`,
/// serta mendukung tag header `[offset:±ms]`.
pub fn parse_lrc_lines(raw: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    let mut global_offset_ms: i64 = 0;

    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        // Cek header `[offset:500]` atau `[offset:-300]`
        if let Some(rest_off) = trimmed
            .strip_prefix("[offset:")
            .or_else(|| trimmed.strip_prefix("[OFFSET:"))
        {
            if let Some(val_s) = rest_off.strip_suffix(']') {
                if let Ok(off) = val_s.trim().parse::<i64>() {
                    global_offset_ms = off.clamp(-15_000, 15_000);
                }
            }
            continue;
        }

        let mut rest = trimmed;
        let mut timestamps: Vec<u64> = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..end];
            if let Some(ms) = parse_lrc_timestamp_ms(tag) {
                timestamps.push(ms);
                rest = rest[end + 1..].trim_start();
            } else {
                // Tag metadata non-waktu seperti [ar:...], [ti:...], [al:...]
                break;
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = rest
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if text.is_empty() || text == "♪" || text == "..." {
            continue;
        }
        for raw_ms in timestamps {
            let adj = (raw_ms as i64 - global_offset_ms).max(0) as u64;
            out.push(LyricLine {
                at_ms: adj,
                text: text.clone(),
            });
        }
    }
    out.sort_by_key(|l| l.at_ms);
    out
}

fn parse_lrc_timestamp_ms(tag: &str) -> Option<u64> {
    let (m_str, s_raw) = tag.trim().split_once(':')?;
    let mins = m_str.trim().parse::<u64>().ok()?;
    let s_norm = s_raw.trim().replace(',', ".");
    let secs = s_norm.parse::<f64>().ok()?;
    if !secs.is_finite() || secs < 0.0 || secs >= 600.0 {
        return None;
    }
    Some(mins.saturating_mul(60_000).saturating_add((secs * 1000.0).round() as u64))
}

fn is_generic_media_source(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    matches!(
        low.as_str(),
        "" | "chrome"
            | "opera"
            | "opera gx"
            | "edge"
            | "firefox"
            | "brave"
            | "vlc"
            | "media"
            | "youtube"
            | "youtube music"
            | "spotify"
            | "music"
            | "unknown"
            | "unknown artist"
    )
}

fn strip_bracketed_noise(input: &str) -> String {
    let noise_terms = [
        "official",
        "music video",
        "lyric",
        "lyrics",
        "audio",
        "video",
        "mv",
        "m/v",
        "visualizer",
        "4k",
        "hd",
        "hq",
        "remaster",
        "live",
        "karaoke",
        "color coded",
        "sub indo",
        "terjemahan",
        "full",
        "explicit",
        "clean",
        "topic",
        "vevo",
    ];
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let open = chars[i];
        let close = match open {
            '(' => Some(')'),
            '[' => Some(']'),
            '【' => Some('】'),
            '「' => Some('」'),
            _ => None,
        };
        if let Some(cl) = close {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == cl) {
                let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                let low = inner.to_ascii_lowercase();
                let is_noise = noise_terms.iter().any(|k| low.contains(k));
                if is_noise {
                    i = i + 2 + rel_end;
                    continue;
                }
            }
        }
        out.push(open);
        i += 1;
    }
    out
}

fn strip_feat_suffix(s: &str) -> String {
    let low = s.to_ascii_lowercase();
    for pat in [" feat.", " ft.", " feat ", " ft ", " featuring "] {
        if let Some(idx) = low.find(pat) {
            let head = s[..idx].trim();
            if head.len() >= 2 {
                return head.to_string();
            }
        }
    }
    s.trim().to_string()
}

/// Membersihkan judul & nama artis mentah dari YouTube / Browser / Spotify menjadi pasangan `(title, artist)` siap-cari LRCLIB.
/// Contoh: `"Tulus - Hati-Hati di Jalan (Official Lyric Video) [4K]"` + `"Opera"` -> `("Hati-Hati di Jalan", "Tulus")`.
pub fn clean_track_and_artist(raw_title: &str, raw_artist: &str) -> (String, String) {
    let mut title = raw_title.trim().replace(['\u{2013}', '\u{2014}'], "-");
    // Buang sufiks tab YouTube (" - YouTube", "| Official ...")
    for tail in [" - YouTube", " - YouTube Music", " | YouTube"] {
        if title.to_ascii_lowercase().ends_with(&tail.to_ascii_lowercase()) {
            let cut = title.len().saturating_sub(tail.len());
            title.truncate(cut);
            title = title.trim().to_string();
        }
    }
    if let Some((head, _)) = title.split_once(" | ") {
        if head.trim().len() >= 3 {
            title = head.trim().to_string();
        }
    }
    title = strip_bracketed_noise(&title);
    title = title.split_whitespace().collect::<Vec<_>>().join(" ");

    let mut artist = raw_artist.trim().to_string();
    for suffix in [" - Topic", " - topic", " VEVO", "VEVO", " Official", " Music"] {
        if artist.ends_with(suffix) && artist.len() > suffix.len() + 1 {
            let cut = artist.len() - suffix.len();
            artist.truncate(cut);
            artist = artist.trim().to_string();
        }
    }
    if is_generic_media_source(&artist) {
        artist.clear();
    }

    // Format YouTube sangat umum: "Artist - Judul Lagu"
    if let Some((lhs, rhs)) = title.split_once(" - ") {
        let lhs_c = lhs.trim();
        let rhs_c = rhs.trim();
        if lhs_c.len() >= 2 && rhs_c.len() >= 2 {
            let artist_matches_lhs = !artist.is_empty()
                && lhs_c
                    .to_ascii_lowercase()
                    .contains(&artist.to_ascii_lowercase());
            let is_youtube_channel_mismatch = !artist.is_empty()
                && !rhs_c
                    .to_ascii_lowercase()
                    .contains(&artist.to_ascii_lowercase())
                && (artist.to_ascii_lowercase().contains("lyrics")
                    || artist.to_ascii_lowercase().contains("music")
                    || artist.to_ascii_lowercase().contains("channel")
                    || artist.to_ascii_lowercase().contains("records")
                    || artist.to_ascii_lowercase().contains("88rising")
                    || artist.to_ascii_lowercase().contains("label"));
            if artist.is_empty() || artist_matches_lhs || is_youtube_channel_mismatch {
                artist = lhs_c.to_string();
                title = rhs_c.to_string();
            }
        }
    }

    title = strip_bracketed_noise(&title)
        .trim_matches(|c: char| matches!(c, '-' | '|' | '"' | '\'' | ' '))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    artist = artist
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (title, artist)
}

/// Memilih kandidat lirik terbaik dari array respons JSON LRCLIB (selalu memprioritaskan `syncedLyrics` + kecocokan durasi).
pub fn pick_best_lrclib_candidate(
    arr: &[Value],
    clean_title: &str,
    clean_artist: &str,
    duration_ms: u64,
) -> Option<(Vec<LyricLine>, bool)> {
    let title_low = clean_title.to_ascii_lowercase();
    let artist_low = clean_artist.to_ascii_lowercase();
    let target_dur_s = if duration_ms > 10_000 {
        Some((duration_ms as f64) / 1000.0)
    } else {
        None
    };
    let wants_variant = |tag: &str| title_low.contains(tag);

    let mut best_synced: Option<(i32, Vec<LyricLine>)> = None;
    let mut best_plain: Option<(i32, Vec<LyricLine>)> = None;

    for item in arr {
        let track_n = item
            .get("trackName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let artist_n = item
            .get("artistName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let cand_dur_s = item.get("duration").and_then(|v| v.as_f64());

        let mut score: i32 = 0;
        if !title_low.is_empty() {
            if track_n == title_low {
                score += 40;
            } else if track_n.contains(&title_low) || title_low.contains(&track_n) {
                score += 22;
            }
        }
        if !artist_low.is_empty() {
            if artist_n == artist_low {
                score += 35;
            } else if artist_n.contains(&artist_low) || artist_low.contains(&artist_n) {
                score += 18;
            }
        }
        if let (Some(ts), Some(cs)) = (target_dur_s, cand_dur_s) {
            let diff = (ts - cs).abs();
            if diff <= 3.5 {
                score += 45;
            } else if diff <= 8.0 {
                score += 25;
            } else if diff <= 18.0 {
                score += 8;
            } else if diff >= 45.0 {
                score -= 20;
            }
        }
        for pen in ["sped up", "slowed", "nightcore", "karaoke", "instrumental", "remix", "8d"] {
            if track_n.contains(pen) && !wants_variant(pen) {
                score -= 28;
            }
        }

        if let Some(synced) = item.get("syncedLyrics").and_then(|v| v.as_str()) {
            let lines = parse_lrc_lines(synced);
            if lines.len() >= 3 {
                let replace = best_synced.as_ref().is_none_or(|(bs, _)| score > *bs);
                if replace {
                    best_synced = Some((score, lines));
                }
                continue;
            }
        }
        if let Some(plain) = item.get("plainLyrics").and_then(|v| v.as_str()) {
            let raw_lines: Vec<String> = plain
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
            if raw_lines.len() >= 3 {
                let total_ms = if duration_ms >= 30_000 {
                    duration_ms.saturating_sub(12_000)
                } else {
                    (raw_lines.len() as u64) * 3_800
                };
                let step = (total_ms / raw_lines.len() as u64).clamp(2_200, 6_000);
                let start_ms = if duration_ms >= 45_000 { 6_000 } else { 2_000 };
                let lines: Vec<LyricLine> = raw_lines
                    .into_iter()
                    .enumerate()
                    .map(|(i, text)| LyricLine {
                        at_ms: start_ms + (i as u64) * step,
                        text,
                    })
                    .collect();
                let replace = best_plain.as_ref().is_none_or(|(bs, _)| score > *bs);
                if replace {
                    best_plain = Some((score, lines));
                }
            }
        }
    }

    if let Some((_, lines)) = best_synced {
        return Some((lines, true));
    }
    best_plain.map(|(_, lines)| (lines, false))
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct LyricsDiskCache {
    entries: BTreeMap<String, CachedLyricEntry>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct CachedLyricEntry {
    synced: bool,
    lines: Vec<LyricLine>,
}

fn lyrics_cache_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("MacBookNotch").join("lyrics-cache.json")
}

fn load_cached_lyrics(cache_key: &str) -> Option<(Vec<LyricLine>, bool)> {
    let raw = fs::read_to_string(lyrics_cache_path()).ok()?;
    let cache: LyricsDiskCache = serde_json::from_str(&raw).ok()?;
    let entry = cache.entries.get(cache_key)?;
    if entry.lines.is_empty() {
        return None;
    }
    Some((entry.lines.clone(), entry.synced))
}

fn save_cached_lyrics(cache_key: &str, lines: &[LyricLine], synced: bool) {
    if lines.is_empty() {
        return;
    }
    let path = lyrics_cache_path();
    let mut cache: LyricsDiskCache = fs::read_to_string(&path)
        .ok()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default();
    if cache.entries.len() >= 120 {
        if let Some(oldest) = cache.entries.keys().next().cloned() {
            cache.entries.remove(&oldest);
        }
    }
    cache.entries.insert(
        cache_key.to_string(),
        CachedLyricEntry {
            synced,
            lines: lines.to_vec(),
        },
    );
    if let Ok(json) = serde_json::to_string(&cache) {
        let _ = write_atomic(&path, json.as_bytes());
    }
}

/// Ambil lirik tersinkronisasi secara cerdas dari cache lokal -> LRCLIB `/api/get` -> `/api/search` berperingkat.
/// Mengembalikan `(lines, is_synced)`.
pub fn fetch_lyrics_lrclib_smart(
    title: &str,
    artist: &str,
    duration_ms: u64,
    bypass_cache: bool,
) -> Result<(Vec<LyricLine>, bool), String> {
    let (clean_title, clean_artist) = clean_track_and_artist(title, artist);
    if clean_title.is_empty() {
        return Ok((Vec::new(), false));
    }
    let cache_key = format!(
        "{}|{}",
        clean_title.to_ascii_lowercase(),
        clean_artist.to_ascii_lowercase()
    );
    if !bypass_cache {
        if let Some(hit) = load_cached_lyrics(&cache_key) {
            return Ok(hit);
        }
    }

    // Tahap 1: `/api/get` terarah bila artis & durasi tersedia (paling presisi!)
    if !clean_artist.is_empty() && duration_ms >= 20_000 {
        let dur_s = (duration_ms as f64 / 1000.0).round() as u64;
        let path = format!(
            "/api/get?track_name={}&artist_name={}&duration={dur_s}",
            url_encode_component(&clean_title),
            url_encode_component(&clean_artist)
        );
        if let Ok(raw) = https_request("lrclib.net", &path, "GET", "", None) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(synced) = val.get("syncedLyrics").and_then(|v| v.as_str()) {
                    let lines = parse_lrc_lines(synced);
                    if lines.len() >= 3 {
                        save_cached_lyrics(&cache_key, &lines, true);
                        return Ok((lines, true));
                    }
                }
            }
        }
    }

    // Tahap 2: `/api/search` berperingkat dengan beberapa variasi query bersih (fallback bertahap)
    let stripped_title = strip_feat_suffix(&clean_title);
    let mut queries: Vec<String> = Vec::new();
    if !clean_artist.is_empty() {
        queries.push(format!(
            "/api/search?track_name={}&artist_name={}",
            url_encode_component(&clean_title),
            url_encode_component(&clean_artist)
        ));
        queries.push(format!(
            "/api/search?q={}",
            url_encode_component(&format!("{clean_artist} {stripped_title}"))
        ));
    }
    queries.push(format!(
        "/api/search?q={}",
        url_encode_component(&stripped_title)
    ));

    let mut last_err: Option<String> = None;
    let mut fallback_plain: Option<Vec<LyricLine>> = None;
    for path in queries {
        match https_request("lrclib.net", &path, "GET", "", None) {
            Ok(raw) => {
                if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&raw) {
                    if let Some((lines, synced)) =
                        pick_best_lrclib_candidate(&arr, &stripped_title, &clean_artist, duration_ms)
                    {
                        if synced {
                            save_cached_lyrics(&cache_key, &lines, true);
                            return Ok((lines, true));
                        }
                        if fallback_plain.is_none() {
                            fallback_plain = Some(lines);
                        }
                    }
                }
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }

    if let Some(plain_lines) = fallback_plain {
        save_cached_lyrics(&cache_key, &plain_lines, false);
        return Ok((plain_lines, false));
    }
    if let Some(err) = last_err {
        return Err(err);
    }
    Ok((Vec::new(), false))
}

/// Wrapper kompatibel untuk pemanggil lama.
pub fn fetch_lyrics_lrclib(title: &str, artist: &str) -> Result<Vec<LyricLine>, String> {
    fetch_lyrics_lrclib_smart(title, artist, 0, false).map(|(lines, _)| lines)
}

/// Kurs mata uang live dari `api.frankfurter.dev`.
pub fn fetch_rates_frankfurter() -> Result<BTreeMap<String, f64>, String> {
    let raw = https_request(
        "api.frankfurter.dev",
        "/v1/latest?base=USD&symbols=IDR,EUR,JPY,SGD,MYR",
        "GET",
        "",
        None,
    )?;
    let val: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let mut map = BTreeMap::new();
    map.insert("USD".to_string(), 1.0);
    if let Some(obj) = val.get("rates").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(num) = v.as_f64() {
                map.insert(k.clone(), num);
            }
        }
    }
    Ok(map)
}

// ---------- Penyimpanan Kunci API BYOK Terenkripsi Windows DPAPI ----------

fn dpapi_key_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("MacBookNotch").join("gemini-byok.dpapi")
}

pub fn has_saved_ai_key() -> bool {
    dpapi_key_path().is_file()
}

pub fn save_ai_key_dpapi(raw_key: &str) -> Result<(), String> {
    let clean = raw_key.trim();
    if clean.len() < 20 || !clean.is_ascii() {
        return Err("API key tidak valid (minimal 20 karakter ASCII)".to_string());
    }
    let mut plain = clean.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &in_blob,
            w!("MacBookNotch.GeminiBYOK.v1"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .map_err(|e| format!("DPAPI enkripsi gagal: {e}"))?;
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let res = write_atomic(&dpapi_key_path(), slice);
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
        res
    }
}

pub fn load_ai_key_dpapi() -> Option<String> {
    let mut cipher = fs::read(dpapi_key_path()).ok()?;
    if cipher.is_empty() {
        return None;
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return None;
        }
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let text = String::from_utf8(slice.to_vec()).ok();
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
        text
    }
}

/// Asisten AI BYOK (Gemini 4-Mode: Tanya / Ringkas / Rapikan / Terjemahkan + pilihan model Flash Lite / Flash).
pub fn ask_gemini_byok_mode(
    prompt: &str,
    mode: notch_core::settings::AiPromptMode,
    fast_model: bool,
) -> Result<String, String> {
    let api_key = load_ai_key_dpapi()
        .ok_or_else(|| "API Key Gemini belum diatur (klik + Key di tab AI BYOK)".to_string())?;
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return Err("Teks/pertanyaan kosong".to_string());
    }
    let model = if fast_model {
        "gemini-flash-lite-latest"
    } else {
        "gemini-flash-latest"
    };
    let payload = serde_json::json!({
        "systemInstruction": {
            "parts": [{"text": mode.system_instruction()}]
        },
        "contents": [{
            "parts": [{"text": trimmed.chars().take(4000).collect::<String>()}]
        }]
    });
    let body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let headers = format!("Content-Type: application/json\r\nx-goog-api-key: {api_key}\r\n");
    let endpoint = format!("/v1beta/models/{model}:generateContent");
    let raw = https_request(
        "generativelanguage.googleapis.com",
        &endpoint,
        "POST",
        &headers,
        Some(&body),
    )?;
    let val: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let reply = val
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Respons Gemini kosong atau API key ditolak".to_string())?;
    Ok(reply.to_string())
}

pub fn ask_gemini_byok(prompt: &str) -> Result<String, String> {
    ask_gemini_byok_mode(prompt, notch_core::settings::AiPromptMode::Ask, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_timestamps_correctly() {
        let lrc = "[offset:500]\n[ar:NIKI]\n[00:05.50][01:02,00] Baris chorus\n[00:10.00] Baris kedua\ninvalid\n";
        let lines = parse_lrc_lines(lrc);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].at_ms, 5_000);
        assert_eq!(lines[0].text, "Baris chorus");
        assert_eq!(lines[1].at_ms, 9_500);
        assert_eq!(lines[2].at_ms, 61_500);
        assert_eq!(lines[2].text, "Baris chorus");
    }

    #[test]
    fn cleans_youtube_and_browser_track_metadata() {
        let (t1, a1) = clean_track_and_artist(
            "Tulus - Hati-Hati di Jalan (Official Lyric Video) [4K]",
            "Opera",
        );
        assert_eq!(t1, "Hati-Hati di Jalan");
        assert_eq!(a1, "Tulus");

        let (t2, a2) = clean_track_and_artist("Lowkey (Official Audio)", "NIKI - Topic");
        assert_eq!(t2, "Lowkey");
        assert_eq!(a2, "NIKI");
    }

    #[test]
    fn picks_synced_duration_matched_candidate_over_first_plain_entry() {
        let arr = vec![
            serde_json::json!({
                "trackName": "Yellow",
                "artistName": "Coldplay",
                "duration": 267.0,
                "syncedLyrics": null,
                "plainLyrics": "Look at the stars\nLook how they shine\nAnd everything you do"
            }),
            serde_json::json!({
                "trackName": "Yellow (Sped Up)",
                "artistName": "Coldplay",
                "duration": 210.0,
                "syncedLyrics": "[00:01.00] Fast 1\n[00:05.00] Fast 2\n[00:09.00] Fast 3"
            }),
            serde_json::json!({
                "trackName": "Yellow",
                "artistName": "Coldplay",
                "duration": 267.0,
                "syncedLyrics": "[00:34.00] Look at the stars\n[00:37.00] Look how they shine for you\n[00:43.00] And everything you do"
            }),
        ];
        let (lines, synced) =
            pick_best_lrclib_candidate(&arr, "Yellow", "Coldplay", 266_500).expect("must pick");
        assert!(synced, "harus memprioritaskan syncedLyrics");
        assert_eq!(lines[0].text, "Look at the stars");
    }
}
