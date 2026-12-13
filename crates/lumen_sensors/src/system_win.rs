// [Diubah oleh Gemini - 2026-12-08] Sensor Baterai, CPU %, & RAM % murni Win32 (0 crate sysinfo)

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSample {
    pub battery_pct: u8,
    pub battery_charging: bool,
    pub cpu_pct: u8,
    pub ram_pct: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
}

#[derive(Default)]
pub struct SystemMetricsMonitor {
    prev_times: Option<(u64, u64, u64)>,
}

impl SystemMetricsMonitor {
    pub fn sample(&mut self) -> SystemSample {
        let (battery_pct, battery_charging) = read_battery();
        let (ram_pct, ram_used_gb, ram_total_gb) = read_memory();
        let cpu_pct = self.read_cpu();
        SystemSample {
            battery_pct,
            battery_charging,
            cpu_pct,
            ram_pct,
            ram_used_gb,
            ram_total_gb,
        }
    }

    fn read_cpu(&mut self) -> u8 {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let ok = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok();
        if !ok {
            return 0;
        }
        let cur = (ft_to_u64(idle), ft_to_u64(kernel), ft_to_u64(user));
        let pct = match self.prev_times {
            Some((pi, pk, pu)) => compute_cpu_pct((pi, pk, pu), cur),
            None => 0,
        };
        self.prev_times = Some(cur);
        pct
    }
}

pub fn compute_cpu_pct(prev: (u64, u64, u64), cur: (u64, u64, u64)) -> u8 {
    let d_idle = cur.0.saturating_sub(prev.0);
    let d_kernel = cur.1.saturating_sub(prev.1);
    let d_user = cur.2.saturating_sub(prev.2);
    let total = d_kernel.saturating_add(d_user);
    if total == 0 {
        return 0;
    }
    let busy = total.saturating_sub(d_idle);
    ((busy as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_battery() -> (u8, bool) {
    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_err() {
        return (100, true);
    }
    let pct = if sps.BatteryLifePercent <= 100 {
        sps.BatteryLifePercent
    } else {
        100
    };
    let charging = sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0;
    (pct, charging)
}

fn read_memory() -> (u8, f32, f32) {
    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut ms) }.is_err() {
        return (0, 0.0, 0.0);
    }
    let gib = 1024.0 * 1024.0 * 1024.0;
    let total = (ms.ullTotalPhys as f64 / gib) as f32;
    let used = (ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys) as f64 / gib) as f32;
    (ms.dwMemoryLoad.min(100) as u8, used, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_delta_computes_accurate_busy_percentage() {
        // kernel+user delta = 1000, idle delta = 750 -> 25% busy
        assert_eq!(compute_cpu_pct((100, 200, 100), (850, 1000, 300)), 25);
        assert_eq!(compute_cpu_pct((100, 100, 100), (100, 100, 100)), 0);
    }

    #[test]
    fn live_system_metrics_reads_valid_memory_and_battery() {
        let mut mon = SystemMetricsMonitor::default();
        let s = mon.sample();
        assert!(s.battery_pct <= 100);
        assert!(s.ram_total_gb > 1.0, "RAM total Windows harus > 1 GB");
        assert!(s.ram_pct <= 100);
    }
}
