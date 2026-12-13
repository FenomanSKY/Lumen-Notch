// [Diubah oleh Gemini - 2026-12-13] Desktop-scoped InstanceMutex, aktivasi ulang instance saat relaunch, & mode CLI --banner-watchdog / --restore-banners
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hotkeys;
mod pro_windows;
mod tray;
mod win32;

use notch_core::settings::Settings;
use notch_render::device::GraphicsDevice;
use notch_render::scenes::render_all_qa_snapshots;
use notch_sensors::banner_win::{
    restore_banners_from_journal, run_banner_watchdog, BannerSuppressor,
};
use std::path::PathBuf;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::StationsAndDesktops::{
    GetThreadDesktop, GetUserObjectInformationW, UOI_NAME,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};

/// Menghasilkan nama mutex tunggal per desktop Win32 sehingga proses di desktop terisolasi
/// TIDAK PERNAH memblokir peluncuran MacBook Notch di desktop utama pengguna (`Default`).
fn desktop_scoped_mutex_name(desktop_name: &str) -> String {
    let clean: String = desktop_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(48)
        .collect();
    if clean.is_empty() {
        "Local\\MacBookNotch.V2.Default".to_string()
    } else {
        format!("Local\\MacBookNotch.V2.{clean}")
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

fn install_crash_logger() {
    std::panic::set_hook(Box::new(|info| {
        // Pulihkan banner notifikasi Windows seketika bila terjadi panic!
        let _ = notch_sensors::banner_win::restore_default_banners_now();
        let log_path = Settings::default_config_path()
            .parent()
            .map(|p| p.join("crash.log"))
            .unwrap_or_else(|| PathBuf::from("crash.log"));
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if log_path.is_file() {
            let old = log_path.with_file_name("crash.old.log");
            let _ = std::fs::rename(&log_path, old);
        }
        let bt = std::backtrace::Backtrace::capture();
        let msg = format!(
            "[{}] MacBook Notch v2.0.0 PANIC: {info}\nBacktrace:\n{bt}\n",
            chrono::Local::now().to_rfc3339()
        );
        let _ = std::fs::write(&log_path, msg);
    }));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Mode Kernel Watchdog fallback (0% CPU): menunggu PID induk mati lalu pulihkan banner notifikasi Windows
    if let Some(pos) = args.iter().position(|a| a == "--banner-watchdog") {
        let pid = args
            .get(pos + 1)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let journal = args
            .get(pos + 2)
            .map(PathBuf::from)
            .unwrap_or_else(BannerSuppressor::default_path);
        let _ = run_banner_watchdog(pid, &journal);
        return;
    }

    // Mode Pemulihan Darurat Banner Notifikasi Windows secara manual
    if args.iter().any(|a| a == "--restore-banners") {
        let _ = restore_banners_from_journal(&BannerSuppressor::default_path());
        return;
    }

    install_crash_logger();

    // Mode Headless Visual QA: --render-snapshots <dir>
    if let Some(pos) = args.iter().position(|a| a == "--render-snapshots") {
        let out_dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("qa/snapshots"));
        match render_all_qa_snapshots(&out_dir) {
            Ok(reports) => {
                let mut failed = 0usize;
                for rep in &reports {
                    let is_opaque = rep.name.contains("settings-")
                        || rep.name.contains("topbar-macos")
                        || rep.name.contains("launchpad-fullscreen")
                        || rep.name.contains("snip-region-overlay")
                        || rep.name.contains("color-loupe-overlay");
                    let alpha_ok = is_opaque || rep.audit.corner_max_alpha == 0;
                    let ok = !rep.hit_overlap
                        && rep.audit.non_transparent_pixels > 200
                        && alpha_ok;
                    if !ok {
                        failed += 1;
                    }
                    println!(
                        "{:<34} dpi={:>3} px={}x{} lit={:>7} cornerA={} overlap={} {}",
                        rep.name,
                        rep.dpi as u32,
                        rep.audit.width_px,
                        rep.audit.height_px,
                        rep.audit.non_transparent_pixels,
                        rep.audit.corner_max_alpha,
                        rep.hit_overlap,
                        if ok { "PASS" } else { "FAIL" }
                    );
                }
                println!(
                    "SUMMARY: {}/{} snapshots passed -> {}",
                    reports.len() - failed,
                    reports.len(),
                    out_dir.display()
                );
                if failed > 0 {
                    std::process::exit(1);
                }
                return;
            }
            Err(err) => {
                eprintln!("Snapshot render failed: {err:?}");
                std::process::exit(1);
            }
        }
    }

    // Mode Diagnostik Mandiri: --probe
    if args.iter().any(|a| a == "--probe") {
        let dev = GraphicsDevice::new_headless_warp();
        let cfg = Settings::default();
        println!(
            "MacBook Notch v2.0.0 Probe | warp_ok={} | default_shape={:?} | drag_delay={}ms",
            dev.is_ok(),
            cfg.shape,
            cfg.drag_return_delay_ms
        );
        if dev.is_err() {
            std::process::exit(1);
        }
        return;
    }

    let open_settings = args.iter().any(|a| a == "--settings");
    let _guard = match InstanceMutex::acquire() {
        Some(g) => g,
        None => {
            // Aplikasi sudah berjalan di desktop aktif -> bangunkan & buka panel Notch di depan mata pengguna!
            let _ = win32::activate_existing_instance(open_settings);
            return;
        }
    };

    if let Err(err) = win32::run_app(open_settings) {
        let _ = notch_sensors::banner_win::restore_default_banners_now();
        eprintln!("MacBook Notch runtime error: {err:?}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_scoped_mutex_name_isolates_different_desktops_and_sanitizes() {
        assert_eq!(
            desktop_scoped_mutex_name("Default"),
            "Local\\MacBookNotch.V2.Default"
        );
        assert_ne!(
            desktop_scoped_mutex_name("Default"),
            desktop_scoped_mutex_name("Sandbox_Desk_1")
        );
        assert_eq!(
            desktop_scoped_mutex_name("  /\\:*? "),
            "Local\\MacBookNotch.V2.Default"
        );
    }
}
