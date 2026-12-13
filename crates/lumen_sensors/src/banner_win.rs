// [Diubah oleh Gemini - 2026-12-13] Sembunyikan Banner Notifikasi Windows (Strict 1 Proses: 0 watchdog anak, pemulihan via Journal + RunOnce + Panic/Shutdown Hook)

use lumen_core::guard::write_atomic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_ENUMERATE_SUB_KEYS, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD,
    REG_SZ, REG_VALUE_TYPE,
};

const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const RUNONCE_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce");
pub const RUNONCE_VALUE_NAME: &str = "LumenSafeRecovery";
const RUNONCE_VALUE_W: PCWSTR = w!("LumenSafeRecovery");
const BANNER_VAL: PCWSTR = w!("ShowBanner");
const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedRegVal {
    kind: u32,
    bytes: Vec<u8>,
}

type Journal = BTreeMap<String, Option<SavedRegVal>>;

/// Memulihkan seluruh nilai `ShowBanner` dari berkas journal pada root registry yang ditentukan.
pub fn restore_banners_from_journal_for_root(journal_path: &Path, root_key: &str) -> usize {
    let Ok(raw) = fs::read_to_string(journal_path) else {
        return 0;
    };
    let mut restored = 0usize;
    if let Ok(journal) = serde_json::from_str::<Journal>(&raw) {
        for (rel, orig) in journal {
            if !valid_rel_key(&rel) {
                continue;
            }
            let full = format!("{root_key}\\{rel}");
            match orig {
                Some(v) => restore_banner_val(&full, &v),
                None => {
                    // Tulis 1 lalu hapus agar WpnUserService Windows 11 menerima transisi perubahan 0 -> 1 -> default secara instan
                    restore_banner_val(
                        &full,
                        &SavedRegVal {
                            kind: REG_DWORD.0,
                            bytes: 1u32.to_le_bytes().to_vec(),
                        },
                    );
                    delete_banner_val(&full);
                }
            }
            restored += 1;
        }
    }
    let _ = fs::remove_file(journal_path);
    restored
}

/// Memulihkan seluruh banner notifikasi Windows dari berkas journal pada root resmi Windows.
pub fn restore_banners_from_journal(journal_path: &Path) -> usize {
    restore_banners_from_journal_for_root(journal_path, ROOT)
}

/// Membangun string perintah aman `RunOnce` untuk pemulihan otomatis sesi setelah crash/force-kill.
pub fn build_runonce_recovery_command(exe_path: &Path) -> String {
    format!("\"{}\" --recover-session", exe_path.to_string_lossy())
}

/// Menulis entri pengaman sementara `HKCU\...\RunOnce\LumenSafeRecovery` (0 proses background!).
pub fn register_runonce_recovery(exe_path: &Path) -> bool {
    let cmd = build_runonce_recovery_command(exe_path);
    let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUNONCE_KEY, Some(0), KEY_WRITE, &mut hkey).is_err() {
            return false;
        }
        let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
        let ok = RegSetValueExW(hkey, RUNONCE_VALUE_W, Some(0), REG_SZ, Some(bytes)).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

/// Menghapus entri sementara `HKCU\...\RunOnce\LumenSafeRecovery` saat sesi kembali bersih.
pub fn clear_runonce_recovery() {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUNONCE_KEY, Some(0), KEY_SET_VALUE, &mut hkey).is_ok()
        {
            let _ = RegDeleteValueW(hkey, RUNONCE_VALUE_W);
            let _ = RegCloseKey(hkey);
        }
    }
}

/// Pemulihan sinkron instan memakai jalur journal bawaan + hapus entri `RunOnce` (aman saat Quit / `WM_ENDSESSION` / Panic).
pub fn restore_default_banners_now() -> usize {
    let n = restore_banners_from_journal(&BannerSuppressor::default_path());
    clear_runonce_recovery();
    n
}

fn apply_banners_for_root_with_originals(
    root_key: &str,
    journal_path: &Path,
    originals: &mut Journal,
) -> usize {
    let mut subkeys = Vec::new();
    collect_subkeys(root_key, "", 0, &mut subkeys);
    if subkeys.is_empty() {
        return 0;
    }
    let mut journal = originals.clone();
    let mut targets = Vec::new();
    for rel in subkeys {
        if !valid_rel_key(&rel) {
            continue;
        }
        let full = format!("{root_key}\\{rel}");
        let orig = read_banner_val(&full);
        if orig
            .as_ref()
            .is_some_and(|v| v.kind == REG_DWORD.0 && v.bytes == [0, 0, 0, 0])
        {
            continue;
        }
        journal.entry(rel).or_insert(orig);
        targets.push(full);
    }
    if targets.is_empty() {
        return 0;
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&journal) {
        if write_atomic(journal_path, &bytes).is_ok() {
            *originals = journal;
            for full in &targets {
                set_banner_zero(full);
            }
            return targets.len();
        }
    }
    0
}

#[cfg(test)]
fn apply_banners_for_root(root_key: &str, journal_path: &Path) -> usize {
    let mut originals = BTreeMap::new();
    apply_banners_for_root_with_originals(root_key, journal_path, &mut originals)
}

/// Pengelola aman `ShowBanner=0` Windows dengan pemulihan otomatis (Strict 1 Proses: 0 helper anak, pakai Journal + `RunOnce` + Panic/Shutdown Hook).
pub struct BannerSuppressor {
    journal_path: PathBuf,
    active: bool,
    originals: Journal,
}

impl BannerSuppressor {
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Lumen")
            .join("windows-notification-banners.json")
    }

    pub fn new(journal_path: PathBuf) -> Self {
        let mut s = Self {
            journal_path,
            active: false,
            originals: BTreeMap::new(),
        };
        // Pulihkan sisa crash/reboot paksa sebelumnya saat startup
        s.restore();
        s
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled == self.active {
            return;
        }
        if !enabled {
            self.restore();
            return;
        }
        self.apply();
    }

    fn apply(&mut self) {
        let applied = apply_banners_for_root_with_originals(
            ROOT,
            &self.journal_path,
            &mut self.originals,
        );
        self.active = true;
        if applied > 0 || self.journal_path.is_file() {
            if let Ok(exe) = std::env::current_exe() {
                let _ = register_runonce_recovery(&exe);
            }
        }
    }

    pub fn restore(&mut self) {
        self.active = false;
        let _ = restore_banners_from_journal(&self.journal_path);
        self.originals.clear();
        clear_runonce_recovery();
    }
}

impl Drop for BannerSuppressor {
    fn drop(&mut self) {
        if self.active || Path::new(&self.journal_path).is_file() {
            self.restore();
        }
    }
}

fn valid_rel_key(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('\\')
        && !rel.ends_with('\\')
        && !rel.contains("..")
        && rel.len() <= 260
}

fn collect_subkeys(root: &str, prefix: &str, depth: usize, out: &mut Vec<String>) {
    if depth > MAX_DEPTH || out.len() >= 400 {
        return;
    }
    let full = if prefix.is_empty() {
        root.to_string()
    } else {
        format!("{root}\\{prefix}")
    };
    let h_sub = HSTRING::from(&full);
    let mut hkey = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(h_sub.as_ptr()),
            Some(0),
            KEY_ENUMERATE_SUB_KEYS,
            &mut hkey,
        )
    }
    .is_err()
    {
        return;
    }
    let mut idx = 0u32;
    let mut children = Vec::new();
    loop {
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let err = unsafe {
            RegEnumKeyExW(
                hkey,
                idx,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if err == ERROR_NO_MORE_ITEMS {
            break;
        }
        if err != WIN32_ERROR(0) {
            break;
        }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}\\{name}")
        };
        children.push(rel);
        idx += 1;
    }
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    for rel in children {
        out.push(rel.clone());
        collect_subkeys(root, &rel, depth + 1, out);
    }
}

fn read_banner_val(full_key: &str) -> Option<SavedRegVal> {
    let h_sub = HSTRING::from(full_key);
    let mut hkey = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(h_sub.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
    }
    .is_err()
    {
        return None;
    }
    let mut kind = REG_VALUE_TYPE::default();
    let mut buf = [0u8; 64];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        RegQueryValueExW(
            hkey,
            BANNER_VAL,
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
    }
    .is_ok();
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if ok {
        Some(SavedRegVal {
            kind: kind.0,
            bytes: buf[..len as usize].to_vec(),
        })
    } else {
        None
    }
}

fn set_banner_zero(full_key: &str) {
    let val = SavedRegVal {
        kind: REG_DWORD.0,
        bytes: vec![0, 0, 0, 0],
    };
    restore_banner_val(full_key, &val);
}

fn restore_banner_val(full_key: &str, val: &SavedRegVal) {
    let h_sub = HSTRING::from(full_key);
    let mut hkey = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(h_sub.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
    }
    .is_err()
    {
        return;
    }
    unsafe {
        let _ = RegSetValueExW(
            hkey,
            BANNER_VAL,
            Some(0),
            REG_VALUE_TYPE(val.kind),
            Some(&val.bytes),
        );
        let _ = RegCloseKey(hkey);
    }
}

fn delete_banner_val(full_key: &str) {
    let h_sub = HSTRING::from(full_key);
    let mut hkey = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(h_sub.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
    }
    .is_err()
    {
        return;
    }
    unsafe {
        let _ = RegDeleteValueW(hkey, BANNER_VAL);
        let _ = RegCloseKey(hkey);
    }
}

#[cfg(test)]
fn create_test_reg_key(full_key: &str) {
    use windows::Win32::System::Registry::{RegCreateKeyExW, KEY_WRITE, REG_OPTION_NON_VOLATILE};
    let h_sub = HSTRING::from(full_key);
    let mut hkey = HKEY::default();
    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(h_sub.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if res == WIN32_ERROR(0) {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(test)]
fn delete_test_reg_tree(full_key: &str) {
    use windows::Win32::System::Registry::RegDeleteTreeW;
    let h_sub = HSTRING::from(full_key);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(h_sub.as_ptr()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_restore_reverts_default_and_explicit_show_banner_without_child_process() {
        let pid = std::process::id();
        let test_root = format!("Software\\LumenTest\\BannerRestore_{pid}");
        let journal = std::env::temp_dir().join(format!("lumen_banner_restore_{pid}.json"));
        let _ = fs::remove_file(&journal);

        // Siapkan 2 subkey uji: app_default (tanpa ShowBanner) & app_one (ShowBanner=1)
        let k_default = format!("{test_root}\\TestAppDefault");
        let k_one = format!("{test_root}\\TestAppOne");
        create_test_reg_key(&k_default);
        create_test_reg_key(&k_one);
        restore_banner_val(
            &k_one,
            &SavedRegVal {
                kind: REG_DWORD.0,
                bytes: 1u32.to_le_bytes().to_vec(),
            },
        );

        let applied = apply_banners_for_root(&test_root, &journal);
        assert_eq!(applied, 2);
        assert_eq!(
            read_banner_val(&k_default).map(|v| v.bytes),
            Some(vec![0, 0, 0, 0])
        );
        assert_eq!(
            read_banner_val(&k_one).map(|v| v.bytes),
            Some(vec![0, 0, 0, 0])
        );

        // Pemulihan sinkron dari journal (strict 1 proses tanpa helper anak)
        let restored = restore_banners_from_journal_for_root(&journal, &test_root);

        let after_default = read_banner_val(&k_default);
        let after_one = read_banner_val(&k_one);
        delete_test_reg_tree(&test_root);
        let _ = fs::remove_file(&journal);

        assert_eq!(restored, 2);
        assert!(after_default.is_none(), "ShowBanner asal None harus kembali dihapus");
        assert_eq!(
            after_one.map(|v| v.bytes),
            Some(1u32.to_le_bytes().to_vec()),
            "ShowBanner asal 1 harus kembali 1"
        );
        assert!(!journal.exists(), "File journal wajib terhapus pasca pemulihan");
    }

    #[test]
    fn runonce_recovery_command_quotes_exe_path_and_passes_recover_session_flag() {
        let cmd = build_runonce_recovery_command(Path::new(
            r"C:\Users\demo\AppData\Local\Programs\Lumen\lumen.exe",
        ));
        assert_eq!(
            cmd,
            r#""C:\Users\demo\AppData\Local\Programs\Lumen\lumen.exe" --recover-session"#
        );
    }
}
