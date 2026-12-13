// [Diubah oleh Gemini - 2026-12-13] Entry point tunggal 1-proses Lumen Notch (OSS) & Lumen Full Environment (Open-Core)

mod cli;
mod env_bridge;
mod hotkeys;
mod pro_windows;
mod recovery;
mod tray;
mod win32;

use crate::cli::{dispatch_cli_if_oneshot, parse_cli_args, CliCommand};
use crate::recovery::{
    install_emergency_recovery_hooks, migrate_legacy_config_dir_if_needed,
    restore_user_environment_now,
};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::StationsAndDesktops::{
    GetThreadDesktop, GetUserObjectInformationW, UOI_NAME,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};

/// Menghasilkan nama mutex tunggal per desktop Win32 sehingga proses di desktop terisolasi
/// TIDAK PERNAH memblokir peluncuran Lumen di desktop utama pengguna (`Default`).
fn desktop_scoped_mutex_name(desktop_name: &str) -> String {
    let clean: String = desktop_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(48)
        .collect();
    if clean.is_empty() {
        "Local\\Lumen.V3.Default".to_string()
    } else {
        format!("Local\\Lumen.V3.{clean}")
    }
}

fn current_desktop_name() -> String {
    unsafe {
        let Ok(hdesk) = GetThreadDesktop(GetCurrentThreadId()) else {
            return "Default".to_string();
        };
        let mut buf = [0u16; 128];
        let mut needed = 0u32;
        if GetUserObjectInformationW(
            HANDLE(hdesk.0),
            UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            (buf.len() * std::mem::size_of::<u16>()) as u32,
            Some(&mut needed),
        )
        .is_ok()
        {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let name = String::from_utf16_lossy(&buf[..len]);
            if !name.trim().is_empty() {
                return name;
            }
        }
        "Default".to_string()
    }
}

struct InstanceMutex(HANDLE);

impl InstanceMutex {
    fn acquire() -> Option<Self> {
        let name = desktop_scoped_mutex_name(&current_desktop_name());
        let hname = HSTRING::from(&name);
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(hname.as_ptr())).ok()? };
        let already = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
        if already {
            unsafe {
                let _ = CloseHandle(handle);
            }
            None
        } else {
            Some(Self(handle))
        }
    }
}

impl Drop for InstanceMutex {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Titik masuk bersama untuk biner tunggal `lumen-notch.exe` (OSS) dan `lumen.exe` (Full Environment).
pub fn run_entry() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = parse_cli_args(&args);

    if let Some(code) = dispatch_cli_if_oneshot(&cmd) {
        if code != 0 {
            std::process::exit(code);
        }
        return;
    }

    let open_settings = matches!(cmd, CliCommand::RunGui { open_settings: true });

    let _ = migrate_legacy_config_dir_if_needed();
    install_emergency_recovery_hooks(env_bridge::active_product_name());

    let _guard = match InstanceMutex::acquire() {
        Some(g) => g,
        None => {
            // Aplikasi sudah berjalan di desktop aktif -> bangunkan & buka panel Lumen Notch di depan mata pengguna!
            let _ = win32::activate_existing_instance(open_settings);
            return;
        }
    };

    if let Err(err) = win32::run_app(open_settings) {
        let _ = restore_user_environment_now();
        eprintln!("{} runtime error: {err:?}", env_bridge::active_product_name());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_scoped_mutex_name_isolates_different_desktops_and_sanitizes() {
        assert_eq!(desktop_scoped_mutex_name("Default"), "Local\\Lumen.V3.Default");
        assert_ne!(
            desktop_scoped_mutex_name("Default"),
            desktop_scoped_mutex_name("Sandbox_Desk_1")
        );
        assert_eq!(desktop_scoped_mutex_name("  /\\:*? "), "Local\\Lumen.V3.Default");
    }
}
