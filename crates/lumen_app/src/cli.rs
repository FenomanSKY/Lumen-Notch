// [Diubah oleh Gemini - 2026-12-13] Subcommand CLI biner tunggal 1-proses (--restore-banners, --recover-shell, --guard, --export-icon-preview, --render-snapshots, --probe)

use crate::env_bridge;
use crate::recovery::restore_user_environment_now;
use lumen_core::guard::{
    apply_hosts_file_atomic, default_domains, validate_domain, write_atomic, GuardDoc,
    DEFAULT_HOSTS_PATH, HELPER_EXE_NAME, HELPER_INSTALL_DIR, SCHEDULED_TASK_NAME,
};
use lumen_core::icon::render_icon_preview_sheet_pbgra;
use lumen_core::settings::Settings;
use lumen_render::device::GraphicsDevice;
use lumen_render::scenes::render_all_qa_snapshots;
use lumen_render::snapshot::save_bgra_png;
use lumen_sensors::banner_win::{restore_banners_from_journal, BannerSuppressor};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Mode eksekusi biner tunggal hasil parsing argumen baris perintah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    RestoreBanners {
        journal: PathBuf,
    },
    RecoverSession,
    GuardAction {
        action: String,
        config_path: PathBuf,
        hosts_path: PathBuf,
        status_path: Option<PathBuf>,
    },
    RenderSnapshots {
        out_dir: PathBuf,
    },
    ExportIconPreview {
        out_path: PathBuf,
    },
    Probe,
    RunGui {
        open_settings: bool,
    },
}

pub fn parse_cli_args(args: &[String]) -> CliCommand {
    if let Some(pos) = args
        .iter()
        .position(|a| a == "--restore-banners" || a == "restore-banners")
    {
        let journal = find_opt(args, pos + 1, "--journal")
            .map(PathBuf::from)
            .unwrap_or_else(BannerSuppressor::default_path);
        return CliCommand::RestoreBanners { journal };
    }

    if args
        .iter()
        .any(|a| a == "--recover-session" || a == "--recover-shell")
    {
        return CliCommand::RecoverSession;
    }

    if let Some(pos) = args.iter().position(|a| a == "--guard") {
        let action = args
            .get(pos + 1)
            .cloned()
            .unwrap_or_else(|| "apply".to_string());
        let config_path = find_opt(args, pos + 2, "--config")
            .map(PathBuf::from)
            .unwrap_or_else(GuardDoc::default_path);
        let hosts_path = find_opt(args, pos + 2, "--hosts")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_HOSTS_PATH));
        let status_path = find_opt(args, pos + 2, "--status").map(PathBuf::from);
        return CliCommand::GuardAction {
            action,
            config_path,
            hosts_path,
            status_path,
        };
    }

    if let Some(pos) = args.iter().position(|a| a == "--render-snapshots") {
        let out_dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("qa/snapshots"));
        return CliCommand::RenderSnapshots { out_dir };
    }

    if let Some(pos) = args.iter().position(|a| a == "--export-icon-preview") {
        let out_path = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("qa/lumen-icon-preview.png"));
        return CliCommand::ExportIconPreview { out_path };
    }

    if args.iter().any(|a| a == "--probe") {
        return CliCommand::Probe;
    }

    CliCommand::RunGui {
        open_settings: args.iter().any(|a| a == "--settings"),
    }
}

fn find_opt<'a>(args: &'a [String], start: usize, flag: &str) -> Option<&'a str> {
    let mut i = start;
    while i < args.len() {
        if args[i] == flag && i + 1 < args.len() {
            return Some(args[i + 1].as_str());
        }
        i += 1;
    }
    None
}

/// Menjalankan subcommand non-GUI. Mengembalikan `Some(exit_code)` bila perintah sudah ditangani dan aplikasi harus keluar.
pub fn dispatch_cli_if_oneshot(cmd: &CliCommand) -> Option<i32> {
    match cmd {
        CliCommand::RestoreBanners { journal } => {
            let _ = restore_banners_from_journal(journal);
            lumen_sensors::banner_win::clear_runonce_recovery();
            Some(0)
        }
        CliCommand::RecoverSession => {
            let _ = restore_user_environment_now();
            Some(0)
        }
        CliCommand::GuardAction {
            action,
            config_path,
            hosts_path,
            status_path,
        } => Some(run_guard_cli(action, config_path, hosts_path, status_path.as_deref())),
        CliCommand::ExportIconPreview { out_path } => {
            let (w, h, pbgra) = render_icon_preview_sheet_pbgra();
            match save_bgra_png(out_path, w, h, &pbgra) {
                Ok(()) => {
                    println!("ICON_PREVIEW_OK: {} ({}x{})", out_path.display(), w, h);
                    Some(0)
                }
                Err(err) => {
                    eprintln!("Icon preview export failed: {err:?}");
                    Some(1)
                }
            }
        }
        CliCommand::RenderSnapshots { out_dir } => match render_all_qa_snapshots(out_dir) {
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
                Some(if failed > 0 { 1 } else { 0 })
            }
            Err(err) => {
                eprintln!("Snapshot render failed: {err:?}");
                Some(1)
            }
        },
        CliCommand::Probe => {
            let dev = GraphicsDevice::new_headless_warp();
            let cfg = Settings::default();
            println!(
                "{} v{} Probe | edition={} | warp_ok={} | default_shape={:?} | drag_delay={}ms",
                env_bridge::active_product_name(),
                env!("CARGO_PKG_VERSION"),
                env_bridge::edition_tag(),
                dev.is_ok(),
                cfg.shape,
                cfg.drag_return_delay_ms
            );
            Some(if dev.is_ok() { 0 } else { 1 })
        }
        CliCommand::RunGui { .. } => None,
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GuardStatusDoc {
    ok: bool,
    action: String,
    applied_count: usize,
    error: Option<String>,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn current_user() -> String {
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user = std::env::var("USERNAME").unwrap_or_default();
    if !domain.is_empty() && !user.is_empty() {
        format!("{domain}\\{user}")
    } else if !user.is_empty() {
        user
    } else {
        "BUILTIN\\Users".to_string()
    }
}

fn build_task_xml(user_id: &str, exe_path: &Path, config_path: &Path) -> String {
    let u = xml_escape(user_id);
    let exe = xml_escape(&exe_path.to_string_lossy());
    let args = xml_escape(&format!(
        "--guard apply --config \"{}\"",
        config_path.to_string_lossy()
    ));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>Lumen Guard</Author>
    <Description>Menerapkan daftar blokir hosts Lumen Focus Guard tanpa UAC berulang.</Description>
  </RegistrationInfo>
  <Triggers />
  <Principals>
    <Principal id="Author">
      <UserId>{u}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>Queue</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>true</Hidden>
    <ExecutionTimeLimit>PT2M</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{args}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn flush_dns() {
    let _ = Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

fn load_effective_domains(config_path: &Path) -> Result<(bool, Vec<String>), String> {
    let raw = fs::read_to_string(config_path)
        .map_err(|e| format!("Gagal membaca guard.json: {e}"))?;
    let doc: GuardDoc =
        serde_json::from_str(&raw).map_err(|e| format!("Format guard.json tidak valid: {e}"))?;
    if !doc.blocker.enabled || doc.blocker.uninstall_requested {
        return Ok((false, Vec::new()));
    }
    let mut set = BTreeSet::new();
    if doc.blocker.default_list {
        for d in default_domains() {
            set.insert(d);
        }
    }
    for d in &doc.blocker.domains {
        if let Ok(valid) = validate_domain(d) {
            set.insert(valid);
        }
    }
    Ok((true, set.into_iter().collect()))
}

fn run_guard_action(action: &str, config_path: &Path, hosts_path: &Path) -> Result<usize, String> {
    match action {
        "apply" => {
            let (enabled, domains) = load_effective_domains(config_path)?;
            let count = if enabled && !domains.is_empty() {
                apply_hosts_file_atomic(hosts_path, Some(&domains))?
            } else {
                apply_hosts_file_atomic(hosts_path, None)?
            };
            flush_dns();
            Ok(count)
        }
        "remove" => {
            let count = apply_hosts_file_atomic(hosts_path, None)?;
            flush_dns();
            Ok(count)
        }
        "install" => {
            let self_exe =
                std::env::current_exe().map_err(|e| format!("current_exe gagal: {e}"))?;
            let install_dir = PathBuf::from(HELPER_INSTALL_DIR);
            fs::create_dir_all(&install_dir)
                .map_err(|e| format!("Gagal membuat folder Program Files: {e}"))?;
            let target_exe = install_dir.join(HELPER_EXE_NAME);
            if self_exe != target_exe {
                fs::copy(&self_exe, &target_exe)
                    .map_err(|e| format!("Gagal menyalin biner guard ke Program Files: {e}"))?;
            }
            let xml = build_task_xml(&current_user(), &target_exe, config_path);
            let xml_path = std::env::temp_dir().join("lumen-guard-task.xml");
            let utf16: Vec<u8> = std::iter::once(0xFEFF_u16)
                .chain(xml.encode_utf16())
                .flat_map(u16::to_le_bytes)
                .collect();
            fs::write(&xml_path, &utf16).map_err(|e| format!("Gagal tulis XML task: {e}"))?;
            let out = Command::new("schtasks")
                .args([
                    "/Create",
                    "/TN",
                    SCHEDULED_TASK_NAME,
                    "/XML",
                    &xml_path.to_string_lossy(),
                    "/F",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("schtasks gagal: {e}"))?;
            let _ = fs::remove_file(&xml_path);
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            run_guard_action("apply", config_path, hosts_path)
        }
        "uninstall" => {
            let _ = apply_hosts_file_atomic(hosts_path, None);
            flush_dns();
            let _ = Command::new("schtasks")
                .args(["/Delete", "/TN", SCHEDULED_TASK_NAME, "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            Ok(0)
        }
        other => Err(format!("Aksi guard tidak dikenal: {other}")),
    }
}

fn run_guard_cli(
    action: &str,
    config_path: &Path,
    hosts_path: &Path,
    status_path: Option<&Path>,
) -> i32 {
    let res = run_guard_action(action, config_path, hosts_path);
    let status = match &res {
        Ok(count) => GuardStatusDoc {
            ok: true,
            action: action.to_string(),
            applied_count: *count,
            error: None,
        },
        Err(err) => GuardStatusDoc {
            ok: false,
            action: action.to_string(),
            applied_count: 0,
            error: Some(err.clone()),
        },
    };
    if let Some(sp) = status_path {
        if let Ok(bytes) = serde_json::to_vec_pretty(&status) {
            let _ = write_atomic(sp, &bytes);
        }
    }
    if res.is_ok() {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn cli_parser_dispatches_single_process_recovery_and_guard_flags() {
        assert_eq!(
            parse_cli_args(&s(&["lumen.exe", "--recover-session"])),
            CliCommand::RecoverSession
        );
        assert_eq!(
            parse_cli_args(&s(&["lumen.exe", "--recover-shell"])),
            CliCommand::RecoverSession
        );
        assert_eq!(
            parse_cli_args(&s(&[
                "lumen.exe",
                "--restore-banners",
                "--journal",
                r"C:\tmp\j.json"
            ])),
            CliCommand::RestoreBanners {
                journal: PathBuf::from(r"C:\tmp\j.json")
            }
        );
        assert_eq!(
            parse_cli_args(&s(&[
                "lumen.exe",
                "--guard",
                "apply",
                "--config",
                r"C:\tmp\guard.json"
            ])),
            CliCommand::GuardAction {
                action: "apply".to_string(),
                config_path: PathBuf::from(r"C:\tmp\guard.json"),
                hosts_path: PathBuf::from(DEFAULT_HOSTS_PATH),
                status_path: None,
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["lumen.exe", "--export-icon-preview", "qa/icon.png"])),
            CliCommand::ExportIconPreview {
                out_path: PathBuf::from("qa/icon.png")
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["lumen.exe", "--settings"])),
            CliCommand::RunGui {
                open_settings: true
            }
        );
        assert_eq!(
            parse_cli_args(&s(&["lumen.exe"])),
            CliCommand::RunGui {
                open_settings: false
            }
        );
    }
}
