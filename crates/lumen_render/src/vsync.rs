// [Diubah oleh Gemini - 2026-12-08] Thread pacing VSync DwmFlush dengan tidur penuh (0% CPU saat idle)

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Pesan Win32 kustom yang dikirim thread VSync ke jendela utama saat frame baru siap dirender.
pub const WM_APP_VSYNC_TICK: u32 = 0x8000 + 41;

/// Pembungkus aman HANDLE event Win32 lintas thread.
struct SyncEvent(HANDLE);

// Safety: HANDLE event Win32 aman dipanggil SetEvent / WaitForSingleObject dari thread lain.
unsafe impl Send for SyncEvent {}
unsafe impl Sync for SyncEvent {}

impl SyncEvent {
    fn new() -> windows::core::Result<Self> {
        let h = unsafe { CreateEventW(None, false, false, None)? };
        Ok(Self(h))
    }

    fn signal(&self) {
        unsafe {
            let _ = SetEvent(self.0);
        }
    }

    fn wait(&self) {
        unsafe {
            let _ = WaitForSingleObject(self.0, INFINITE);
        }
    }
}

impl Drop for SyncEvent {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Thread pacing VSync yang hanya aktif ketika `active` bernilai `true`.
/// Saat idle, thread tidur di `WaitForSingleObject(INFINITE)` sehingga CPU = 0%.
pub struct VsyncPacer {
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    wake: Arc<SyncEvent>,
    handle: Option<JoinHandle<()>>,
}

impl VsyncPacer {
    pub fn start(target_hwnd: HWND) -> windows::core::Result<Self> {
        let active = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(SyncEvent::new()?);

        let a_clone = Arc::clone(&active);
        let s_clone = Arc::clone(&stop);
        let w_clone = Arc::clone(&wake);
        let hwnd_raw = target_hwnd.0 as usize;

        let handle = thread::Builder::new()
            .name("notch-vsync".to_string())
            .spawn(move || {
                let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
                while !s_clone.load(Ordering::Acquire) {
                    if !a_clone.load(Ordering::Acquire) {
                        w_clone.wait();
                        continue;
                    }
                    // Sinkronisasi ke VSync DWM monitor aktif; fallback 16ms bila DWM tidak aktif
                    let ok = unsafe { DwmFlush().is_ok() };
                    if !ok {
                        thread::sleep(Duration::from_millis(16));
                    }
                    if s_clone.load(Ordering::Acquire) {
                        break;
                    }
                    if a_clone.load(Ordering::Acquire) {
                        unsafe {
                            let _ = PostMessageW(
                                Some(hwnd),
                                WM_APP_VSYNC_TICK,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            })
            .ok();

        Ok(Self {
            active,
            stop,
            wake,
            handle,
        })
    }

    /// Membangunkan pacer agar menembakkan tick VSync sampai animasi selesai.
    pub fn set_active(&self, running: bool) {
        let prev = self.active.swap(running, Ordering::AcqRel);
        if running && !prev {
            self.wake.signal();
        }
    }
}

impl Drop for VsyncPacer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.active.store(false, Ordering::Release);
        self.wake.signal();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
