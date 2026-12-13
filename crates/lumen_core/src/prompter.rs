// [Diubah oleh Gemini - 2026-12-09] Model Teleprompter Native (hingga 200.000 karakter, auto-scroll di bawah kamera)

use crate::guard::write_atomic;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_PROMPTER_CHARS: usize = 200_000;

#[derive(Debug, Clone)]
pub struct PrompterState {
    pub open: bool,
    pub playing: bool,
    pub script: String,
    pub scroll_px: f32,
    pub speed_px_per_sec: f32,
    pub font_size: f32,
}

impl Default for PrompterState {
    fn default() -> Self {
        Self {
            open: false,
            playing: false,
            script: "Selamat datang di Teleprompter Lumen Notch.\n\nTempel naskah dari clipboard atau simpan file di prompter.txt untuk mulai membaca tepat di bawah lensa kamera Anda.\n\nAtur kecepatan dengan tombol +/- dan tekan Mulai untuk gulir halus 60 fps.".to_string(),
            scroll_px: 0.0,
            speed_px_per_sec: 34.0,
            font_size: 16.0,
        }
    }
}

impl PrompterState {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen").join("prompter.txt")
    }

    pub fn load_or_default(path: &Path) -> Self {
        let mut st = Self::default();
        if let Ok(raw) = fs::read_to_string(path) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                st.script = trimmed.chars().take(MAX_PROMPTER_CHARS).collect();
            }
        }
        st
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        write_atomic(path, self.script.as_bytes())
    }

    pub fn set_script(&mut self, text: &str) {
        let clean = text.trim();
        if !clean.is_empty() {
            self.script = clean.chars().take(MAX_PROMPTER_CHARS).collect();
            self.scroll_px = 0.0;
        }
    }

    pub fn tick(&mut self, dt_ms: u32) -> bool {
        if !self.open || !self.playing {
            return false;
        }
        let dt = (dt_ms as f32) / 1000.0;
        self.scroll_px += self.speed_px_per_sec * dt;
        let max_scroll = (self.script.lines().count().max(4) as f32) * (self.font_size * 1.9);
        if self.scroll_px > max_scroll {
            self.scroll_px = 0.0;
        }
        true
    }

    pub fn adjust_speed(&mut self, delta: f32) {
        self.speed_px_per_sec = (self.speed_px_per_sec + delta).clamp(12.0, 140.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompter_advances_scroll_when_playing() {
        let mut p = PrompterState {
            open: true,
            playing: true,
            ..Default::default()
        };
        assert!(p.tick(500));
        assert!(p.scroll_px > 10.0);
    }
}
