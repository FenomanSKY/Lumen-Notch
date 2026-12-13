// [Diubah oleh Gemini - 2026-12-08] Pembaca Token AI Harian dari log CLI lokal Claude Code & Codex (hanya file hari ini)

use chrono::{DateTime, Local, NaiveDate};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AiTokenTotals {
    pub claude_today: u64,
    pub codex_today: u64,
    pub est_cost_usd: f64,
    pub codex_limit_pct: Option<u8>,
}

impl AiTokenTotals {
    pub fn total(self) -> u64 {
        self.claude_today.saturating_add(self.codex_today)
    }
}

/// Memindai log CLI lokal Claude Code & Codex yang dimodifikasi pada hari lokal `today`.
pub fn scan_ai_tokens_today(today: NaiveDate) -> AiTokenTotals {
    let mut claude_today = 0u64;
    let mut codex_today = 0u64;
    let mut codex_limit_pct: Option<u8> = None;

    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let claude_root = home.join(".claude").join("projects");
        let mut files = Vec::new();
        collect_today_jsonl(&claude_root, today, 3, &mut files);
        for f in files {
            claude_today = claude_today.saturating_add(sum_claude_jsonl(&f, today));
        }

        let mut codex_roots = vec![home.join(".codex").join("sessions")];
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            let orca_codex = appdata.join("orca").join("codex-accounts");
            if let Ok(rd) = fs::read_dir(orca_codex) {
                for ent in rd.flatten() {
                    let cand = ent.path().join("home").join("sessions");
                    if cand.is_dir() {
                        codex_roots.push(cand);
                    }
                }
            }
        }
        let mut cfiles = Vec::new();
        for root in codex_roots {
            collect_today_jsonl(&root, today, 5, &mut cfiles);
        }
        for f in cfiles {
            let (toks, lim) = sum_codex_jsonl(&f, today);
            codex_today = codex_today.saturating_add(toks);
            if let Some(p) = lim {
                codex_limit_pct = Some(p);
            }
        }
    }

    // Estimasi biaya konservatif (rata-rata input/output: Claude ~$9/1M, Codex ~$4/1M)
    let est_cost_usd =
        (claude_today as f64 / 1_000_000.0) * 9.0 + (codex_today as f64 / 1_000_000.0) * 4.0;

    AiTokenTotals {
        claude_today,
        codex_today,
        est_cost_usd,
        codex_limit_pct,
    }
}

fn collect_today_jsonl(dir: &Path, today: NaiveDate, depth: u8, out: &mut Vec<PathBuf>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let Ok(meta) = ent.metadata() else {
            continue;
        };
        if meta.is_dir() {
            collect_today_jsonl(&p, today, depth - 1, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            let modified_today = meta
                .modified()
                .ok()
                .map(|m| DateTime::<Local>::from(m).date_naive() == today)
                .unwrap_or(false);
            if modified_today {
                out.push(p);
            }
        }
    }
}

pub fn parse_claude_line_tokens(line: &str, today: NaiveDate) -> u64 {
    if !line.contains("\"usage\"") {
        return 0;
    }
    let Ok(val) = serde_json::from_str::<Value>(line) else {
        return 0;
    };
    if let Some(ts) = val.get("timestamp").and_then(|v| v.as_str()) {
        if let Ok(dt) = DateTime::parse_from_rfc3339(ts) {
            if dt.with_timezone(&Local).date_naive() != today {
                return 0;
            }
        }
    }
    let usage = val
        .get("message")
        .and_then(|m| m.get("usage"))
        .or_else(|| val.get("usage"));
    let Some(u) = usage else {
        return 0;
    };
    let inp = u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    let out = u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    let cw = u
        .get("cache_creation_input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    inp.saturating_add(out).saturating_add(cw)
}

pub fn parse_codex_line_tokens(line: &str, today: NaiveDate) -> u64 {
    if !line.contains("token_count") && !line.contains("last_token_usage") {
        return 0;
    }
    let Ok(val) = serde_json::from_str::<Value>(line) else {
        return 0;
    };
    if let Some(ts) = val.get("timestamp").and_then(|v| v.as_str()) {
        if let Ok(dt) = DateTime::parse_from_rfc3339(ts) {
            if dt.with_timezone(&Local).date_naive() != today {
                return 0;
            }
        }
    }
    let usage = val
        .get("payload")
        .and_then(|p| p.get("info"))
        .and_then(|i| i.get("last_token_usage"))
        .or_else(|| val.get("info").and_then(|i| i.get("last_token_usage")));
    let Some(u) = usage else {
        return 0;
    };
    let inp = u.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    let cached = u
        .get("cached_input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let out = u.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    inp.saturating_sub(cached).saturating_add(out)
}

fn sum_claude_jsonl(path: &Path, today: NaiveDate) -> u64 {
    let Ok(f) = File::open(path) else {
        return 0;
    };
    let mut sum = 0u64;
    for line in BufReader::new(f).lines().map_while(Result::ok) {
        sum = sum.saturating_add(parse_claude_line_tokens(&line, today));
    }
    sum
}

fn sum_codex_jsonl(path: &Path, today: NaiveDate) -> (u64, Option<u8>) {
    let Ok(f) = File::open(path) else {
        return (0, None);
    };
    let mut sum = 0u64;
    let mut limit_pct = None;
    for line in BufReader::new(f).lines().map_while(Result::ok) {
        sum = sum.saturating_add(parse_codex_line_tokens(&line, today));
        if line.contains("rate_limits") {
            if let Ok(val) = serde_json::from_str::<Value>(&line) {
                if let Some(pct) = val
                    .pointer("/payload/rate_limits/primary/used_percent")
                    .or_else(|| val.pointer("/rate_limits/primary/used_percent"))
                    .and_then(|v| v.as_f64())
                {
                    limit_pct = Some(pct.round().clamp(0.0, 100.0) as u8);
                }
            }
        }
    }
    (sum, limit_pct)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_and_codex_jsonl_usage_entries_for_matching_day() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let claude = r#"{"timestamp":"2026-12-08T10:00:00+07:00","message":{"usage":{"input_tokens":1200,"output_tokens":300,"cache_creation_input_tokens":500,"cache_read_input_tokens":9999}}}"#;
        assert_eq!(parse_claude_line_tokens(claude, today), 2000);

        let codex = r#"{"timestamp":"2026-12-08T11:00:00+07:00","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":5000,"cached_input_tokens":4000,"output_tokens":600}}}}"#;
        assert_eq!(parse_codex_line_tokens(codex, today), 1600);
    }
}
