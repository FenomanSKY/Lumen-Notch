// [Diubah oleh Gemini - 2026-12-13] Pemulihan darurat 4-lapis (Strict 1 Proses) & migrasi konfigurasi non-destruktif MacBookNotch -> Lumen

use lumen_core::settings::Settings;
use lumen_sensors::banner_win::restore_default_banners_now;
use lumen_sensors::desktop_pro_win::restore_taskbar_and_shell_now;
use std::fs;
use std::path::{Path, PathBuf};
use windows::Win32::System::Diagnostics::Debug::{
    SetUnhandledExceptionFilter, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
};

/// Daftar berkas konfigurasi warisan yang dimigrasi otomatis non-destruktif dari `MacBookNotch` ke `Lumen`.
const LEGACY_MIGRATION_FILES: &[&str] = &[
    "settings.json",
    "shelf.json",
    "calendar.json",
    "notes.json",
    "guard.json",
    "finance.json",
    "prompter.json",
    "wellness.json",
    "lyrics-cache.json",
];

/// Memulihkan banner notifikasi Windows + Taskbar/Explorer seketika (dipanggil dari Quit, WM_ENDSESSION, Panic, Exception, & Hotkey `Ctrl+Alt+Shift+E`).
pub fn restore_user_environment_now() -> usize {
    let restored = restore_default_banners_now();
    restore_taskbar_and_shell_now();
    restored
}

/// Filter SEH tingkat OS Windows untuk memulihkan banner & shell sebelum crash native (access violation, dsb.).
unsafe extern "system" fn unhandled_exception_recovery(_info: *const EXCEPTION_POINTERS) -> i32 {
    let _ = restore_default_banners_now();
    restore_taskbar_and_shell_now();
    EXCEPTION_CONTINUE_SEARCH
}

/// Memasang pengaman crash & panic 1-proses (berjalan bahkan pada profil rilis `panic = "abort"`).
pub fn install_emergency_recovery_hooks(product_name: &'static str) {
    unsafe {
        let _ = SetUnhandledExceptionFilter(Some(unhandled_exception_recovery));
    }

    std::panic::set_hook(Box::new(move |info| {
        let _ = restore_user_environment_now();
        let log_path = Settings::default_config_path()
            .parent()
            .map(|p| p.join("crash.log"))
            .unwrap_or_else(|| PathBuf::from("crash.log"));
        if let Some(parent) = log_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if log_path.is_file() {
            let old = log_path.with_file_name("crash.old.log");
            let _ = fs::rename(&log_path, old);
        }
        let bt = std::backtrace::Backtrace::capture();
        let msg = format!(
            "[{}] {} v{} PANIC: {info}\nBacktrace:\n{bt}\n",
            chrono::Local::now().to_rfc3339(),
            product_name,
            env!("CARGO_PKG_VERSION"),
        );
        let _ = fs::write(&log_path, msg);
    }));
}

/// Migrasi konfigurasi non-destruktif dari `%LOCALAPPDATA%\MacBookNotch` ke `%LOCALAPPDATA%\Lumen`
/// jika folder tujuan belum memiliki `settings.json` (tidak pernah menimpa konfigurasi `Lumen` yang sudah ada).
pub fn migrate_legacy_config_dir_if_needed() -> usize {
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return 0;
    };
    migrate_legacy_config_dir_at(&base.join("MacBookNotch"), &base.join("Lumen"))
}

pub fn migrate_legacy_config_dir_at(legacy_dir: &Path, target_dir: &Path) -> usize {
    if !legacy_dir.is_dir() || target_dir.join("settings.json").is_file() {
        return 0;
    }
    if fs::create_dir_all(target_dir).is_err() {
        return 0;
    }
    let mut copied = 0usize;
    for name in LEGACY_MIGRATION_FILES {
        let src = legacy_dir.join(name);
        let dst = target_dir.join(name);
        if src.is_file() && !dst.is_file() && fs::copy(&src, &dst).is_ok() {
            copied += 1;
        }
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_migration_copies_once_without_overwriting_existing_lumen_config() {
        let root = std::env::temp_dir().join(format!("lumen_mig_test_{}", std::process::id()));
        let legacy = root.join("MacBookNotch");
        let target = root.join("Lumen");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
        fs::write(legacy.join("notes.json"), r#"["catatan lama"]"#).unwrap();

        let first = migrate_legacy_config_dir_at(&legacy, &target);
        assert_eq!(first, 2);
        assert!(legacy.join("settings.json").is_file(), "sumber lama tidak boleh dihapus");
        assert_eq!(
            fs::read_to_string(target.join("settings.json")).unwrap(),
            r#"{"theme":"dark"}"#
        );

        // Ubah settings Lumen lalu panggil migrasi lagi -> tidak boleh menimpa!
        fs::write(target.join("settings.json"), r#"{"theme":"light"}"#).unwrap();
        let second = migrate_legacy_config_dir_at(&legacy, &target);
        assert_eq!(second, 0);
        assert_eq!(
            fs::read_to_string(target.join("settings.json")).unwrap(),
            r#"{"theme":"light"}"#
        );

        let _ = fs::remove_dir_all(&root);
    }
}
