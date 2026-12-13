// [Diubah oleh Gemini - 2026-12-08] Sensor Privasi Kamera & Mikrofon Windows via Registry CapabilityAccessManager

use crate::PrivacySnapshot;
use std::mem::size_of;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    KEY_READ, REG_SAM_FLAGS, RRF_RT_REG_QWORD,
};

const CONSENT_ROOT: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore");

struct RegKey(HKEY);

impl RegKey {
    fn open(root: HKEY, path: PCWSTR, access: REG_SAM_FLAGS) -> Option<Self> {
        let mut h = HKEY::default();
        unsafe { RegOpenKeyExW(root, path, Some(0), access, &mut h) }
            .ok()
            .ok()?;
        Some(Self(h))
    }

    fn qword(&self, name: PCWSTR) -> Option<u64> {
        let mut val = 0u64;
        let mut bytes = size_of::<u64>() as u32;
        let res = unsafe {
            RegGetValueW(
                self.0,
                PCWSTR::null(),
                name,
                RRF_RT_REG_QWORD,
                None,
                Some((&mut val as *mut u64).cast()),
                Some(&mut bytes),
            )
        };
        (res.is_ok() && bytes == 8).then_some(val)
    }

    fn collect_records(&self, out: &mut Vec<(String, u64, u64)>) {
        let mut buf = [0u16; 256];
        for idx in 0.. {
            let mut len = buf.len() as u32;
            let res = unsafe {
                RegEnumKeyExW(
                    self.0,
                    idx,
                    Some(PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if res == ERROR_NO_MORE_ITEMS || !res.is_ok() {
                break;
            }
            let name = String::from_utf16_lossy(&buf[..len as usize]);
            if name.eq_ignore_ascii_case("NonPackaged") {
                continue;
            }
            let wide = HSTRING::from(&name);
            if let Some(sub) = Self::open(self.0, PCWSTR(wide.as_ptr()), KEY_QUERY_VALUE) {
                let start = sub.qword(w!("LastUsedTimeStart")).unwrap_or(0);
                let stop = sub.qword(w!("LastUsedTimeStop")).unwrap_or(0);
                out.push((name, start, stop));
            }
        }
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Memilih aplikasi paling baru yang masih aktif menggunakan perangkat (`start > 0 && stop == 0`).
pub fn resolve_active_app(records: &[(String, u64, u64)]) -> Option<String> {
    records
        .iter()
        .filter(|(_, start, stop)| *start > 0 && *stop == 0)
        .max_by_key(|(_, start, _)| *start)
        .map(|(raw, _, _)| prettify_capability_key(raw))
}

pub fn prettify_capability_key(raw: &str) -> String {
    // NonPackaged memakai `#` sebagai pengganti `\` pada path exe
    let tail = raw.rsplit('#').next().unwrap_or(raw);
    let clean = tail
        .strip_suffix(".exe")
        .or_else(|| tail.strip_suffix(".EXE"))
        .unwrap_or(tail);
    // UWP package biasanya berformat `Publisher.AppName_hash`
    let base = clean.split('_').next().unwrap_or(clean);
    let final_part = base.rsplit('.').next().unwrap_or(base);
    if final_part.is_empty() {
        "Aplikasi".to_string()
    } else {
        final_part.to_string()
    }
}

fn active_for_capability(root: &RegKey, cap: PCWSTR) -> Option<String> {
    let key = RegKey::open(root.0, cap, KEY_READ)?;
    let mut records = Vec::new();
    key.collect_records(&mut records);
    if let Some(non_pkg) = RegKey::open(key.0, w!("NonPackaged"), KEY_READ) {
        non_pkg.collect_records(&mut records);
    }
    resolve_active_app(&records)
}

pub fn read_privacy_status() -> PrivacySnapshot {
    let Some(root) = RegKey::open(HKEY_CURRENT_USER, CONSENT_ROOT, KEY_READ) else {
        return PrivacySnapshot::default();
    };
    let mic_app = active_for_capability(&root, w!("microphone"));
    let cam_app = active_for_capability(&root, w!("webcam"));
    PrivacySnapshot {
        cam_active: cam_app.is_some(),
        mic_active: mic_app.is_some(),
        cam_app,
        mic_app,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_latest_active_nonpackaged_app_and_ignores_stopped() {
        let recs = vec![
            ("C:#Program Files#Google#Chrome#Application#chrome.exe".to_string(), 100, 120),
            ("C:#Users#dev#AppData#Local#Discord#Discord.exe".to_string(), 200, 0),
            ("Microsoft.WindowsCamera_8wekyb3d8bbwe".to_string(), 180, 0),
        ];
        assert_eq!(resolve_active_app(&recs).as_deref(), Some("Discord"));
    }

    #[test]
    fn prettifies_uwp_and_exe_names() {
        assert_eq!(prettify_capability_key("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
        assert_eq!(prettify_capability_key("C:#Windows#obs64.exe"), "obs64");
    }
}
