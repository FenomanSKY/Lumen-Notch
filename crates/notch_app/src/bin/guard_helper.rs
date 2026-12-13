// [Diubah oleh Gemini - 2026-12-13] Helper macbook-notch-guard.exe: hosts/Scheduled Task + Kernel Banner Watchdog anti-force-stop (0% CPU)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use notch_core::guard::{
    apply_hosts_file_atomic, default_domains, validate_domain, write_atomic, GuardDoc,
    DEFAULT_HOSTS_PATH, HELPER_EXE_NAME, HELPER_INSTALL_DIR, SCHEDULED_TASK_NAME,
};
use notch_sensors::banner_win::{
    restore_banners_from_journal, run_banner_watchdog, BannerSuppressor,
};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HelperStatus {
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
    let args = xml_escape(&format!("apply --config \"{}\"", config_path.to_string_lossy()));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>MacBook Notch Guard</Author>
    <Description>Menerapkan daftar blokir hosts MacBook Notch Guard tanpa UAC berulang.</Description>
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

fn run_action(action: &str, config_path: &Path, hosts_path: &Path) -> Result<usize, String> {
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
                    .map_err(|e| format!("Gagal menyalin helper ke Program Files: {e}"))?;
            }
            let xml = build_task_xml(&current_user(), &target_exe, config_path);
            let xml_path = std::env::temp_dir().join("macbook-notch-guard-task.xml");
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
            run_action("apply", config_path, hosts_path)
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
        other => Err(format!("Aksi helper tidak dikenal: {other}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let action = args.get(1).map(String::as_str).unwrap_or("apply");

    // Mode Kernel Watchdog ringan (0% CPU): menunggu PID induk mati lalu langsung pulihkan banner notifikasi Windows
    if action == "banner-watchdog" || action == "restore-banners" {
        let mut parent_pid: u32 = 0;
        let mut journal_path = BannerSuppressor::default_path();
        let mut i = 2;
        while i < args.len() {
            match args[i].as_str() {
                "--pid" if i + 1 < args.len() => {
                    parent_pid = args[i + 1].parse().unwrap_or(0);
                    i += 2;
                }
                "--journal" if i + 1 < args.len() => {
                    journal_path = PathBuf::from(&args[i + 1]);
                    i += 2;
                }
                _ => i += 1,
            }
        }
        if action == "banner-watchdog" {
            let _ = run_banner_watchdog(parent_pid, &journal_path);
        } else {
            let _ = restore_banners_from_journal(&journal_path);
        }
        return ExitCode::SUCCESS;
    }

    let mut config_path = GuardDoc::default_path();
    let mut hosts_path = PathBuf::from(DEFAULT_HOSTS_PATH);
    let mut status_path: Option<PathBuf> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--config" if i + 1 < args.len() => {
                config_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--hosts" if i + 1 < args.len() => {
                hosts_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--status" if i + 1 < args.len() => {
                status_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            _ => i += 1,
        }
    }

    let res = run_action(action, &config_path, &hosts_path);
    let status = match &res {
        Ok(count) => HelperStatus {
            ok: true,
            action: action.to_string(),
            applied_count: *count,
            error: None,
        },
        Err(err) => HelperStatus {
            ok: false,
            action: action.to_string(),
            applied_count: 0,
            error: Some(err.clone()),
        },
    };
    if let Some(sp) = status_path {
        if let Ok(bytes) = serde_json::to_vec_pretty(&status) {
            let _ = write_atomic(&sp, &bytes);
        }
    }
    if res.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
