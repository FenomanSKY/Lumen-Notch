// [Diubah oleh Gemini - 2026-12-12] Sensor & Mixer Audio Per-App Windows via WASAPI + MasterPeakMeter ter-cache 25Hz untuk Garis Bloom responsif beat

use lumen_core::navigation::AudioAppEntry;
use std::collections::HashMap;
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Pembaca puncak audio master WASAPI ter-cache (~0.01 ms per sample, 0 alokasi) untuk animasi Garis Bloom mengikuti beat lagu.
#[derive(Default)]
pub struct MasterPeakMeter {
    meter: Option<IAudioMeterInformation>,
    retry_cooldown: u8,
}

impl MasterPeakMeter {
    fn ensure_meter(&mut self) -> Option<&IAudioMeterInformation> {
        if self.meter.is_none() {
            if self.retry_cooldown > 0 {
                self.retry_cooldown -= 1;
                return None;
            }
            let acquired: windows::core::Result<IAudioMeterInformation> = (|| unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
                device.Activate(CLSCTX_ALL, None)
            })();
            match acquired {
                Ok(m) => self.meter = Some(m),
                Err(_) => {
                    self.retry_cooldown = 25;
                    return None;
                }
            }
        }
        self.meter.as_ref()
    }

    /// Membaca puncak volume output speaker saat ini dalam rentang `0.0..=1.0`.
    pub fn sample(&mut self) -> f32 {
        let Some(meter) = self.ensure_meter() else {
            return 0.0;
        };
        match unsafe { meter.GetPeakValue() } {
            Ok(v) if v.is_finite() => v.clamp(0.0, 1.0),
            _ => {
                // Perangkat output berubah/terputus -> muat ulang pada panggilan berikutnya
                self.meter = None;
                self.retry_cooldown = 10;
                0.0
            }
        }
    }
}

/// Membaca sesi audio WASAPI aktif pada output default beserta puncak beat tertinggi (0..1).
pub fn sample_audio_sessions() -> (Vec<AudioAppEntry>, f32) {
    let mut by_pid: HashMap<u32, AudioAppEntry> = HashMap::new();
    let mut max_peak = 0.0f32;

    let res: windows::core::Result<()> = (|| unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = mgr.GetSessionEnumerator()?;
        let count = list.GetCount()?;

        for idx in 0..count {
            let Ok(ctrl) = list.GetSession(idx) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            let (vol, muted) = ctrl
                .cast::<ISimpleAudioVolume>()
                .ok()
                .map(|v| {
                    let level = v.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0);
                    let m = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    (level, m)
                })
                .unwrap_or((1.0, false));
            let peak = ctrl
                .cast::<IAudioMeterInformation>()
                .ok()
                .and_then(|m| m.GetPeakValue().ok())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);

            if !muted && peak > max_peak {
                max_peak = peak;
            }

            let entry = by_pid.entry(pid).or_insert_with(|| AudioAppEntry {
                pid,
                name: process_display_name(pid),
                volume: vol,
                muted,
                peak,
            });
            entry.peak = entry.peak.max(peak);
            entry.volume = vol;
            entry.muted = muted;
        }
        Ok(())
    })();

    if res.is_err() {
        return (Vec::new(), 0.0);
    }

    let mut apps: Vec<AudioAppEntry> = by_pid.into_values().collect();
    apps.sort_by(|a, b| {
        b.peak
            .partial_cmp(&a.peak)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.cmp(&b.name))
    });
    apps.truncate(4);
    (apps, max_peak)
}

/// Toggle status mute semua sesi audio WASAPI milik `target_pid`.
pub fn toggle_mute_pid(target_pid: u32) -> bool {
    let res: windows::core::Result<bool> = (|| unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = mgr.GetSessionEnumerator()?;
        let count = list.GetCount()?;
        let mut toggled = false;

        for idx in 0..count {
            let Ok(ctrl) = list.GetSession(idx) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if ctrl2.GetProcessId().unwrap_or(0) != target_pid {
                continue;
            }
            if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                let cur = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                if vol.SetMute(!cur, std::ptr::null()).is_ok() {
                    toggled = true;
                }
            }
        }
        Ok(toggled)
    })();
    res.unwrap_or(false)
}

fn process_display_name(pid: u32) -> String {
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return format!("App #{pid}");
    };
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .is_ok()
    };
    unsafe {
        let _ = CloseHandle(handle);
    }
    if !ok || len == 0 {
        return format!("App #{pid}");
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    let file = full.rsplit('\\').next().unwrap_or(&full);
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    match stem.to_ascii_lowercase().as_str() {
        "msedge" => "Edge".to_string(),
        "chrome" => "Chrome".to_string(),
        "spotify" => "Spotify".to_string(),
        "discord" => "Discord".to_string(),
        "firefox" => "Firefox".to_string(),
        _ => stem.to_string(),
    }
}
