// [Diubah oleh Gemini - 2026-12-09] Catatan Mini + Checklist To-Do + Pengingat + Sticky Note Pin lokal (atomik + backup)

use crate::guard::write_atomic;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_NOTES: usize = 200;
pub const MAX_STICKY_NOTES: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TodoItem {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MiniNote {
    pub id: String,
    pub title: String,
    pub body: String,
    pub pinned_sticky: bool,
    pub color_hex: u32,
    pub tasks: Vec<TodoItem>,
    pub updated_at: u64,
}

impl Default for MiniNote {
    fn default() -> Self {
        Self {
            id: "n-1".to_string(),
            title: "Catatan Utama".to_string(),
            body: "Fokus selesaikan target hari ini.".to_string(),
            pinned_sticky: false,
            color_hex: 0x1A2233,
            tasks: Vec::new(),
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotesVault {
    pub version: u32,
    pub notes: Vec<MiniNote>,
    pub active_idx: usize,
}

impl Default for NotesVault {
    fn default() -> Self {
        Self {
            version: 1,
            notes: vec![MiniNote {
                id: "n-default".to_string(),
                title: "Target Hari Ini".to_string(),
                body: "Fokus selesaikan tugas prioritas tanpa distraksi.".to_string(),
                pinned_sticky: false,
                color_hex: 0x1A2233,
                tasks: vec![
                    TodoItem {
                        id: "t-1".to_string(),
                        text: "Tinjau jadwal & prioritas".to_string(),
                        done: false,
                    },
                    TodoItem {
                        id: "t-2".to_string(),
                        text: "Sesi Pomodoro 25 menit".to_string(),
                        done: false,
                    },
                ],
                updated_at: 0,
            }],
            active_idx: 0,
        }
    }
}

impl NotesVault {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen").join("notes.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        let bak = path.with_extension("bak.json");
        let parsed = fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .or_else(|| {
                fs::read_to_string(&bak)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            })
            .unwrap_or_default();
        let mut out = parsed;
        if out.notes.is_empty() {
            out = Self::default();
        }
        out.active_idx = out.active_idx.min(out.notes.len().saturating_sub(1));
        out
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        if path.is_file() {
            let bak = path.with_extension("bak.json");
            let _ = fs::copy(path, &bak);
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(path, &bytes)
    }

    pub fn add_quick_note(&mut self, text: &str, now_ms: u64) -> bool {
        let clean = text.trim();
        if clean.is_empty() {
            return false;
        }
        let mut lines = clean.lines();
        let first = lines.next().unwrap_or(clean).trim();
        let title: String = first.chars().take(42).collect();
        let body = clean.to_string();
        let id = format!("n-{now_ms}-{}", self.notes.len() + 1);
        self.notes.insert(
            0,
            MiniNote {
                id,
                title,
                body,
                pinned_sticky: false,
                color_hex: 0x1A2233,
                tasks: Vec::new(),
                updated_at: now_ms,
            },
        );
        self.notes.truncate(MAX_NOTES);
        self.active_idx = 0;
        true
    }

    pub fn add_task_to_active(&mut self, text: &str, now_ms: u64) -> bool {
        let clean = text.trim();
        if clean.is_empty() {
            return false;
        }
        if let Some(note) = self.notes.get_mut(self.active_idx) {
            note.tasks.push(TodoItem {
                id: format!("t-{now_ms}-{}", note.tasks.len() + 1),
                text: clean.chars().take(90).collect(),
                done: false,
            });
            note.updated_at = now_ms;
            return true;
        }
        false
    }

    pub fn toggle_task(&mut self, task_idx: usize) -> bool {
        if let Some(note) = self.notes.get_mut(self.active_idx) {
            if let Some(t) = note.tasks.get_mut(task_idx) {
                t.done = !t.done;
                return true;
            }
        }
        false
    }

    pub fn toggle_sticky_active(&mut self) -> bool {
        let pinned_count = self.notes.iter().filter(|n| n.pinned_sticky).count();
        if let Some(note) = self.notes.get_mut(self.active_idx) {
            if note.pinned_sticky {
                note.pinned_sticky = false;
                return true;
            } else if pinned_count < MAX_STICKY_NOTES {
                note.pinned_sticky = true;
                return true;
            }
        }
        false
    }

    pub fn cycle_active(&mut self) {
        if !self.notes.is_empty() {
            self.active_idx = (self.active_idx + 1) % self.notes.len();
        }
    }

    pub fn pending_task_count(&self) -> usize {
        self.notes
            .iter()
            .flat_map(|n| n.tasks.iter())
            .filter(|t| !t.done)
            .count()
    }

    pub fn active_note(&self) -> Option<&MiniNote> {
        self.notes.get(self.active_idx).or_else(|| self.notes.first())
    }

    pub fn sticky_notes(&self) -> Vec<&MiniNote> {
        self.notes
            .iter()
            .filter(|n| n.pinned_sticky)
            .take(MAX_STICKY_NOTES)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_note_and_todo_toggle_roundtrip() {
        let mut vault = NotesVault::default();
        assert!(vault.add_quick_note("Beli kopi dan beras\nuntuk besok", 1_000));
        assert_eq!(vault.notes[0].title, "Beli kopi dan beras");
        assert!(vault.add_task_to_active("Cek struk", 1_001));
        assert!(vault.toggle_task(0));
        assert!(vault.notes[0].tasks[0].done);
        assert!(vault.toggle_sticky_active());
        assert_eq!(vault.sticky_notes().len(), 1);
    }
}
