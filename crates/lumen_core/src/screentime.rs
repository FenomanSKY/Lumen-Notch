// [Diubah oleh Gemini - 2026-12-09] Pelacak Screen Time lokal (aplikasi + domain bersih; situs terblokir otomatis disaring & dihapus)

use crate::guard::{default_guard_dir, match_domain, write_atomic};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTimeDay {
    pub date: NaiveDate,
    pub total_sec: u64,
    pub idle_excluded: bool,
    pub hours: [u64; 24],
    pub apps: Vec<AppUsage>,
    pub sites: Vec<SiteUsage>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AppUsage {
    pub exe: String,
    pub name: String,
    pub sec: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SiteUsage {
    pub domain: String,
    pub sec: u64,
}

fn normalized_domain(domain: &str) -> String {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    domain
        .strip_prefix("www.")
        .filter(|rest| rest.contains('.'))
        .unwrap_or(&domain)
        .to_owned()
}

fn redact(day: &mut ScreenTimeDay, blocked: &HashSet<String>) {
    day.sites
        .retain(|site| match_domain(&normalized_domain(&site.domain), blocked).is_none());
}

pub struct ScreenTimeStore {
    dir: PathBuf,
    blocked: HashSet<String>,
    dirty: BTreeMap<NaiveDate, ScreenTimeDay>,
}

impl ScreenTimeStore {
    pub fn default_dir() -> PathBuf {
        default_guard_dir().join("screentime")
    }

    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            blocked: HashSet::new(),
            dirty: BTreeMap::new(),
        }
    }

    pub fn set_blocked(&mut self, domains: HashSet<String>) {
        self.blocked = domains.iter().map(|d| normalized_domain(d)).collect();
        for day in self.dirty.values_mut() {
            redact(day, &self.blocked);
        }
    }

    fn load(&self, date: NaiveDate) -> ScreenTimeDay {
        let path = self.dir.join(format!("{date}.json"));
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(mut day) = serde_json::from_slice::<ScreenTimeDay>(&bytes) {
                redact(&mut day, &self.blocked);
                return day;
            }
        }
        ScreenTimeDay {
            date,
            total_sec: 0,
            idle_excluded: true,
            hours: [0; 24],
            apps: Vec::new(),
            sites: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_seconds(
        &mut self,
        date: NaiveDate,
        hour: usize,
        exe: &str,
        site: Option<&str>,
        idle_ms: u64,
        interactive: bool,
        delta_sec: u64,
    ) {
        if !interactive || idle_ms > 120_000 || exe.is_empty() || hour >= 24 || delta_sec == 0 {
            return;
        }
        let site = site.map(normalized_domain);
        if site
            .as_ref()
            .is_some_and(|d| match_domain(d, &self.blocked).is_some())
        {
            return;
        }
        if !self.dirty.contains_key(&date) {
            let loaded = self.load(date);
            self.dirty.insert(date, loaded);
        }
        let Some(day) = self.dirty.get_mut(&date) else {
            return;
        };
        day.total_sec = day.total_sec.saturating_add(delta_sec);
        day.hours[hour] = day.hours[hour].saturating_add(delta_sec);
        if let Some(app) = day.apps.iter_mut().find(|a| a.exe.eq_ignore_ascii_case(exe)) {
            app.sec = app.sec.saturating_add(delta_sec);
        } else {
            let pretty = exe
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
                .to_string();
            day.apps.push(AppUsage {
                exe: exe.to_string(),
                name: pretty,
                sec: delta_sec,
            });
        }
        if let Some(domain) = site {
            if let Some(row) = day.sites.iter_mut().find(|s| s.domain == domain) {
                row.sec = row.sec.saturating_add(delta_sec);
            } else {
                day.sites.push(SiteUsage {
                    domain,
                    sec: delta_sec,
                });
            }
        }
    }

    pub fn today_summary(&self, date: NaiveDate) -> ScreenTimeDay {
        let mut day = self
            .dirty
            .get(&date)
            .cloned()
            .unwrap_or_else(|| self.load(date));
        redact(&mut day, &self.blocked);
        day.apps.sort_by(|a, b| b.sec.cmp(&a.sec).then(a.exe.cmp(&b.exe)));
        day.sites
            .sort_by(|a, b| b.sec.cmp(&a.sec).then(a.domain.cmp(&b.domain)));
        day
    }

    pub fn flush(&mut self) -> Result<(), String> {
        for (date, day) in &self.dirty {
            let bytes = serde_json::to_vec(day).map_err(|e| e.to_string())?;
            write_atomic(&self.dir.join(format!("{date}.json")), &bytes)?;
        }
        Ok(())
    }
}

pub fn format_duration_short(total_sec: u64) -> String {
    let mins = total_sec / 60;
    let hrs = mins / 60;
    let rem_m = mins % 60;
    if hrs > 0 {
        format!("{hrs}j {rem_m}m")
    } else if mins > 0 {
        format!("{mins}m")
    } else {
        format!("{total_sec}d")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_time_excludes_blocked_sites_and_idle() {
        let dir = std::env::temp_dir().join("lumen_v3_screentime_test");
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = ScreenTimeStore::new(dir.clone());
        store.set_blocked(HashSet::from(["badsite.org".to_string()]));
        let d = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();

        store.record_seconds(d, 10, "chrome.exe", Some("github.com"), 0, true, 120);
        store.record_seconds(d, 10, "chrome.exe", Some("sub.badsite.org"), 0, true, 60);
        store.record_seconds(d, 10, "code.exe", None, 130_000, true, 60);

        let sum = store.today_summary(d);
        assert_eq!(sum.total_sec, 120);
        assert_eq!(sum.sites.len(), 1);
        assert_eq!(sum.sites[0].domain, "github.com");
        assert_eq!(format_duration_short(sum.total_sec), "2m");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
