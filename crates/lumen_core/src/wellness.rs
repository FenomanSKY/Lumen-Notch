// [Diubah oleh Gemini - 2026-12-11] Tambah tick_second_events() untuk memicu obrolan Idle Companion (Pomodoro selesai & istirahat mata 20-20-20)

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const POMODORO_FOCUS_SECS: u32 = 25 * 60;
pub const POMODORO_BREAK_SECS: u32 = 5 * 60;
pub const EYE_20_INTERVAL_SECS: u32 = 20 * 60;
pub const DEFAULT_WATER_GOAL_ML: u32 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PomodoroPhase {
    Focus,
    Break,
}

/// State persisten produktivitas & kesehatan harian pengguna.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WellnessState {
    pub last_date: String,
    pub pomodoro_running: bool,
    pub pomodoro_phase: PomodoroPhase,
    pub pomodoro_focus_mins: u32,
    pub pomodoro_remaining_secs: u32,
    pub pomodoro_sessions_today: u32,
    pub streak_days: u32,
    pub streak_last_checkin: Option<String>,
    pub water_ml_today: u32,
    pub water_goal_ml: u32,
    pub eye20_enabled: bool,
    pub eye20_remaining_secs: u32,
    pub notes: Vec<String>,
}

impl Default for WellnessState {
    fn default() -> Self {
        Self {
            last_date: String::new(),
            pomodoro_running: false,
            pomodoro_phase: PomodoroPhase::Focus,
            pomodoro_focus_mins: 25,
            pomodoro_remaining_secs: POMODORO_FOCUS_SECS,
            pomodoro_sessions_today: 0,
            streak_days: 0,
            streak_last_checkin: None,
            water_ml_today: 0,
            water_goal_ml: DEFAULT_WATER_GOAL_ML,
            eye20_enabled: true,
            eye20_remaining_secs: EYE_20_INTERVAL_SECS,
            notes: vec!["Fokus selesaikan tugas utama hari ini".to_string()],
        }
    }
}

impl WellnessState {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen").join("wellness.json")
    }

    pub fn load_or_default(path: &Path, today: NaiveDate) -> Self {
        let mut st = fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default();
        st.rollover_day(today);
        st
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

    /// Reset penghitung harian (air & sesi pomodoro) saat tanggal berganti.
    pub fn rollover_day(&mut self, today: NaiveDate) -> bool {
        let today_str = today.format("%Y-%m-%d").to_string();
        if self.last_date == today_str {
            return false;
        }
        self.last_date = today_str;
        self.water_ml_today = 0;
        self.pomodoro_sessions_today = 0;
        self.pomodoro_running = false;
        self.pomodoro_phase = PomodoroPhase::Focus;
        self.pomodoro_remaining_secs = POMODORO_FOCUS_SECS;
        self.eye20_remaining_secs = EYE_20_INTERVAL_SECS;
        true
    }

    pub fn toggle_pomodoro(&mut self) {
        self.pomodoro_running = !self.pomodoro_running;
    }

    pub fn reset_pomodoro(&mut self) {
        self.pomodoro_running = false;
        self.pomodoro_phase = PomodoroPhase::Focus;
        let mins = self.pomodoro_focus_mins.clamp(5, 60);
        self.pomodoro_remaining_secs = mins * 60;
    }

    pub fn set_focus_minutes(&mut self, mins: u32) {
        self.pomodoro_focus_mins = mins.clamp(5, 60);
        self.pomodoro_running = false;
        self.pomodoro_phase = PomodoroPhase::Focus;
        self.pomodoro_remaining_secs = self.pomodoro_focus_mins * 60;
    }

    /// Check-in harian Anti-PMO Streak (idempoten per hari).
    pub fn checkin_streak(&mut self, today: NaiveDate) -> bool {
        let today_str = today.format("%Y-%m-%d").to_string();
        if self.streak_last_checkin.as_deref() == Some(today_str.as_str()) {
            return false;
        }
        self.streak_days = self.streak_days.saturating_add(1);
        self.streak_last_checkin = Some(today_str);
        true
    }

    pub fn checked_in_today(&self, today: NaiveDate) -> bool {
        let today_str = today.format("%Y-%m-%d").to_string();
        self.streak_last_checkin.as_deref() == Some(today_str.as_str())
    }

    pub fn streak_plant_stage(&self) -> &'static str {
        match self.streak_days {
            0..=2 => "Benih Baru",
            3..=6 => "Tunas Muda",
            7..=14 => "Daun Rimbun",
            15..=29 => "Pohon Kuat",
            _ => "Hutan Tangguh",
        }
    }

    pub fn streak_badges_unlocked(&self) -> u8 {
        const MILESTONES: [u32; 15] = [1, 3, 5, 7, 10, 14, 21, 30, 45, 60, 90, 120, 180, 270, 365];
        MILESTONES.iter().filter(|&&m| self.streak_days >= m).count() as u8
    }

    pub fn add_water_ml(&mut self, ml: u32) {
        self.water_ml_today = self.water_ml_today.saturating_add(ml).min(8_000);
    }

    pub fn water_pct(&self) -> u8 {
        let goal = self.water_goal_ml.max(250);
        ((self.water_ml_today.saturating_mul(100)) / goal).min(100) as u8
    }

    pub fn toggle_eye20(&mut self) {
        self.eye20_enabled = !self.eye20_enabled;
        if self.eye20_enabled && self.eye20_remaining_secs == 0 {
            self.eye20_remaining_secs = EYE_20_INTERVAL_SECS;
        }
    }

    /// Maju 1 detik (dipanggil dari timer 1 dtk); mengembalikan `true` bila tampilan perlu dirender ulang.
    pub fn tick_second(&mut self) -> bool {
        self.tick_second_events().0
    }

    /// Maju 1 detik dan melaporkan `(changed, pomodoro_focus_completed, eye20_triggered)`.
    pub fn tick_second_events(&mut self) -> (bool, bool, bool) {
        let mut changed = false;
        let mut pomodoro_focus_completed = false;
        let mut eye20_triggered = false;
        if self.pomodoro_running {
            changed = true;
            if self.pomodoro_remaining_secs > 1 {
                self.pomodoro_remaining_secs -= 1;
            } else {
                match self.pomodoro_phase {
                    PomodoroPhase::Focus => {
                        self.pomodoro_sessions_today = self.pomodoro_sessions_today.saturating_add(1);
                        self.pomodoro_phase = PomodoroPhase::Break;
                        self.pomodoro_remaining_secs = POMODORO_BREAK_SECS;
                        pomodoro_focus_completed = true;
                    }
                    PomodoroPhase::Break => {
                        self.pomodoro_phase = PomodoroPhase::Focus;
                        self.pomodoro_remaining_secs = POMODORO_FOCUS_SECS;
                        self.pomodoro_running = false;
                    }
                }
            }
        }
        if self.eye20_enabled {
            let prev_min = self.eye20_remaining_secs / 60;
            if self.eye20_remaining_secs > 1 {
                self.eye20_remaining_secs -= 1;
            } else {
                self.eye20_remaining_secs = EYE_20_INTERVAL_SECS;
                eye20_triggered = true;
                changed = true;
            }
            if self.eye20_remaining_secs / 60 != prev_min {
                changed = true;
            }
        }
        (changed, pomodoro_focus_completed, eye20_triggered)
    }

    pub fn format_pomodoro_mmss(&self) -> String {
        format!(
            "{:02}:{:02}",
            self.pomodoro_remaining_secs / 60,
            self.pomodoro_remaining_secs % 60
        )
    }

    pub fn format_eye20_mins(&self) -> String {
        let mins = self.eye20_remaining_secs.div_ceil(60);
        format!("{mins}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pomodoro_completes_focus_into_break_and_counts_session() {
        let mut w = WellnessState {
            pomodoro_remaining_secs: 2,
            ..Default::default()
        };
        w.toggle_pomodoro();
        assert!(w.tick_second());
        assert_eq!(w.pomodoro_remaining_secs, 1);
        assert!(w.tick_second());
        assert_eq!(w.pomodoro_phase, PomodoroPhase::Break);
        assert_eq!(w.pomodoro_sessions_today, 1);
        assert_eq!(w.pomodoro_remaining_secs, POMODORO_BREAK_SECS);
    }

    #[test]
    fn streak_checkin_is_idempotent_per_day_and_unlocks_badges() {
        let mut w = WellnessState::default();
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        assert!(w.checkin_streak(d1));
        assert!(!w.checkin_streak(d1));
        assert_eq!(w.streak_days, 1);
        assert_eq!(w.streak_badges_unlocked(), 1);
        assert!(w.checkin_streak(d2));
        assert_eq!(w.streak_days, 2);
    }

    #[test]
    fn water_tracker_adds_250ml_and_resets_on_new_day() {
        let mut w = WellnessState::default();
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        w.rollover_day(d1);
        w.add_water_ml(250);
        w.add_water_ml(250);
        assert_eq!(w.water_ml_today, 500);
        assert_eq!(w.water_pct(), 25);
        assert!(w.rollover_day(d2));
        assert_eq!(w.water_ml_today, 0);
    }
}
